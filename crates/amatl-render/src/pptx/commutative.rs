//! Commutative diagrams as native shapes with an equation for every object
//! and label, so a slide stays editable.

use super::*;
use amatl_core::math::cd::Cd;
use amatl_core::math::Node;

const EDGE: f64 = 7.0;
/// Room for an equation number at the right.
const NUMBER: f64 = 90.0;

impl Deck<'_> {
    pub(super) fn commutative(&self, cd: &Cd, number: &Option<String>, x: f64, w: f64, l: &mut Lay) {
        let d = crate::cd::drawing(cd);
        // Equation boxes reach a little past the ink at the top and bottom.
        l.y += EDGE;
        let size = l.size * 1.05;
        // In a narrow column the number goes under the diagram.
        let side = if number.is_some() && w > 4.0 * NUMBER { NUMBER } else { 0.0 };
        let room = (l.bottom - l.y - EDGE).max(40.0);
        let k = (size * crate::cd::slide_scale(&d)).min((w - 2.0 * side) / d.w).min(room / d.h).max(0.01);
        let (dw, dh) = (d.w * k, d.h * k);
        let left = x + (w - dw) / 2.0;
        let ink = if l.color == self.pal.on_fill {
            Paint::OnFill
        } else if l.color == self.pal.muted {
            Paint::Muted
        } else {
            Paint::Ink
        };
        let sc = crate::cd::scene(&d, ink);
        l.items.push(Item { x: left, y: l.y, w: dw, h: dh, body: Body::Scene { sc, k, name: "Diagram".into(), descr: cd.describe() }, step: l.step });
        for t in &d.texts {
            let size = k * crate::cd::text_scale(t.label);
            // The picture uses text style, as the other outputs do.
            let math = Math { tex: t.math.tex.clone(), node: Node::Display(false, Box::new(t.math.node.clone())) };
            let (png, pw, ph) = self.math_png(&math, size, l.color);
            let mut para = Para::new(vec![], size, l.color);
            para.math = Some(math);
            para.align = Al::C;
            para.lh = 1.0;
            // PowerPoint's math font runs wider, so the box has room to spare.
            let (bw, bh) = (t.size.w * k * 1.2 + 2.0 * size, ph + 12.0);
            let mid = t.y + (t.size.down - t.size.up) / 2.0;
            l.items.push(Item {
                x: left + t.x * k - bw / 2.0,
                y: l.y + mid * k - bh / 2.0,
                w: bw,
                h: bh,
                body: Body::Eq { para, png, pw, ph, number: None, key: t.key.clone() },
                step: l.step,
            });
        }
        if let Some(n) = number {
            let mut p = Para::new(vec![Run::new(format!("({n})"), self.body)], BODY * 0.85, l.color);
            p.align = Al::R;
            let h = BODY * 1.3;
            let body = Body::Text { paras: vec![p], fill: None, inset: (0.0, 0.0, 0.0, 0.0), icon: None };
            if side > 0.0 {
                l.items.push(Item { x: x + w - NUMBER, y: l.y + (dh - h) / 2.0, w: NUMBER, h, body, step: l.step });
            } else {
                l.items.push(Item { x, y: l.y + dh + EDGE, w, h, body, step: l.step });
                l.y += h + EDGE;
            }
        }
        l.y += dh + EDGE + GAP;
    }
}
