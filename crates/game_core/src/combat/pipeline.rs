use crate::combat::context::{DamageContext, DamagePhase};

/// 单个伤害修正器：始终声明自己所属的阶段与来源标签
#[derive(Debug, Clone)]
pub struct DamageModifier {
    pub id: String,
    pub phase: DamagePhase,
    pub value: f32,
}

impl DamageModifier {
    pub fn base_flat(id: impl Into<String>, amount: f32) -> Self {
        Self {
            id: id.into(),
            phase: DamagePhase::Base,
            value: amount,
        }
    }

    pub fn additive_pct(id: impl Into<String>, pct: f32) -> Self {
        Self {
            id: id.into(),
            phase: DamagePhase::Additive,
            value: pct,
        }
    }

    pub fn mult(id: impl Into<String>, factor: f32) -> Self {
        Self {
            id: id.into(),
            phase: DamagePhase::Multiplicative,
            value: factor,
        }
    }

    pub fn final_mult(id: impl Into<String>, factor: f32) -> Self {
        Self {
            id: id.into(),
            phase: DamagePhase::FinalModify,
            value: factor,
        }
    }
}

/// 五阶段严格有序结算管线
/// 顺序：Base -> Additive -> Multiplicative -> FinalModify -> Clamp
/// 对同阶段修正器采用交换律累加/累乘，并按 ID 排序记录 Trace，确保「获取顺序无关」
pub fn resolve_damage(ctx: &mut DamageContext, modifiers: &[DamageModifier]) -> f32 {
    if ctx.exceeds_depth() {
        let before = ctx.current_damage;
        ctx.current_damage = 0.0;
        ctx.record(DamagePhase::Clamp, "trigger_depth_guard", before, 0.0);
        return 0.0;
    }

    let mut ordered: Vec<&DamageModifier> = modifiers.iter().collect();
    ordered.sort_by(|a, b| a.phase.cmp(&b.phase).then_with(|| a.id.cmp(&b.id)));

    // 1. Base
    let mut base = ctx.base_damage;
    for m in ordered.iter().filter(|m| m.phase == DamagePhase::Base) {
        let before = base;
        base += m.value;
        ctx.record(DamagePhase::Base, &m.id, before, base);
    }
    ctx.current_damage = base;

    // 2. Additive (汇总加算区，防止不同顺序导致差异)
    let mut add_pct = ctx.additive_bonus;
    for m in ordered.iter().filter(|m| m.phase == DamagePhase::Additive) {
        let before = ctx.current_damage * (1.0 + add_pct);
        add_pct += m.value;
        let after = ctx.current_damage * (1.0 + add_pct);
        ctx.record(DamagePhase::Additive, &m.id, before, after);
    }
    ctx.additive_bonus = add_pct;
    ctx.current_damage *= 1.0 + add_pct;

    // 3. Multiplicative
    let mut mul = ctx.multiplicative;
    for m in ordered.iter().filter(|m| m.phase == DamagePhase::Multiplicative) {
        let before = ctx.current_damage * (mul / ctx.multiplicative.max(f32::EPSILON));
        mul *= m.value;
        let after = ctx.current_damage * (mul / ctx.multiplicative.max(f32::EPSILON));
        ctx.record(DamagePhase::Multiplicative, &m.id, before, after);
    }
    ctx.multiplicative = mul;
    ctx.current_damage *= mul;

    // 4. FinalModify (暴击/易伤/背刺等终乘区)
    let mut fmul = ctx.final_mult;
    for m in ordered.iter().filter(|m| m.phase == DamagePhase::FinalModify) {
        let before = ctx.current_damage * (fmul / ctx.final_mult.max(f32::EPSILON));
        fmul *= m.value;
        let after = ctx.current_damage * (fmul / ctx.final_mult.max(f32::EPSILON));
        ctx.record(DamagePhase::FinalModify, &m.id, before, after);
    }
    ctx.final_mult = fmul;
    ctx.current_damage *= fmul;

    // 5. Clamp / Cap
    let before = ctx.current_damage;
    ctx.current_damage = ctx.current_damage.clamp(ctx.min_damage, ctx.max_damage);
    if (ctx.current_damage - before).abs() > 0.001 {
        ctx.record(DamagePhase::Clamp, "clamp", before, ctx.current_damage);
    }

    ctx.current_damage
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::combat::context::SourceKind;

    #[test]
    fn trigger_depth_prevents_infinite_recursion() {
        let mut ctx = DamageContext::new(SourceKind::Proc, 50.0, DamageContext::MAX_TRIGGER_DEPTH + 1);
        let dmg = resolve_damage(&mut ctx, &[DamageModifier::additive_pct("test", 0.5)]);
        assert_eq!(dmg, 0.0);
        assert_eq!(ctx.trace[0].label, "trigger_depth_guard");
    }

    #[test]
    fn modifier_acquisition_order_does_not_change_result() {
        let m1 = DamageModifier::base_flat("flat", 10.0);
        let m2 = DamageModifier::additive_pct("cinnabar_atk", 0.4);
        let m3 = DamageModifier::additive_pct("azure_combo", 0.25);
        let m4 = DamageModifier::mult("duo_amplify", 1.2);
        let m5 = DamageModifier::final_mult("crit", 1.5);

        let mut c1 = DamageContext::new(SourceKind::Primary, 20.0, 0);
        let r1 = resolve_damage(&mut c1, &[m1.clone(), m2.clone(), m3.clone(), m4.clone(), m5.clone()]);

        let mut c2 = DamageContext::new(SourceKind::Primary, 20.0, 0);
        let r2 = resolve_damage(&mut c2, &[m5, m3, m1, m4, m2]);

        assert!((r1 - r2).abs() < 0.0001);
        // (20 + 10) * (1 + 0.4 + 0.25) * 1.2 * 1.5 = 89.1
        assert!((r1 - 89.1).abs() < 0.001);
    }
}
