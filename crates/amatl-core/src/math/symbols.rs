//! The supported symbol vocabulary. Anything not listed here is an error, never
//! a silent substitution.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Class {
    Ord,
    /// Large operator such as a sum or integral.
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
}

use Class::*;

/// Commands that stand for one symbol.
pub const SYMBOLS: &[(&str, &str, Class)] = &[
    // Greek
    ("alpha", "α", Ord), ("beta", "β", Ord), ("gamma", "γ", Ord), ("delta", "δ", Ord), ("epsilon", "ϵ", Ord),
    ("varepsilon", "ε", Ord), ("zeta", "ζ", Ord), ("eta", "η", Ord), ("theta", "θ", Ord), ("vartheta", "ϑ", Ord),
    ("iota", "ι", Ord), ("kappa", "κ", Ord), ("lambda", "λ", Ord), ("mu", "μ", Ord), ("nu", "ν", Ord), ("xi", "ξ", Ord),
    ("omicron", "ο", Ord), ("pi", "π", Ord), ("varpi", "ϖ", Ord), ("rho", "ρ", Ord), ("varrho", "ϱ", Ord),
    ("sigma", "σ", Ord), ("varsigma", "ς", Ord), ("tau", "τ", Ord), ("upsilon", "υ", Ord), ("phi", "ϕ", Ord),
    ("varphi", "φ", Ord), ("chi", "χ", Ord), ("psi", "ψ", Ord), ("omega", "ω", Ord), ("Gamma", "Γ", Ord),
    ("Delta", "Δ", Ord), ("Theta", "Θ", Ord), ("Lambda", "Λ", Ord), ("Xi", "Ξ", Ord), ("Pi", "Π", Ord),
    ("Sigma", "Σ", Ord), ("Upsilon", "Υ", Ord), ("Phi", "Φ", Ord), ("Psi", "Ψ", Ord), ("Omega", "Ω", Ord),
    // Letters and constants
    ("infty", "∞", Ord), ("partial", "∂", Ord), ("nabla", "∇", Ord), ("hbar", "ℏ", Ord), ("ell", "ℓ", Ord),
    ("Re", "ℜ", Ord), ("Im", "ℑ", Ord), ("aleph", "ℵ", Ord), ("emptyset", "∅", Ord), ("varnothing", "∅", Ord),
    ("forall", "∀", Ord), ("exists", "∃", Ord), ("nexists", "∄", Ord), ("neg", "¬", Ord), ("lnot", "¬", Ord),
    ("top", "⊤", Ord), ("bot", "⊥", Ord), ("angle", "∠", Ord), ("triangle", "△", Ord), ("square", "□", Ord),
    ("blacksquare", "■", Ord), ("star", "⋆", Bin), ("prime", "′", Ord), ("dagger", "†", Bin), ("degree", "°", Ord),
    ("ldots", "…", Ord), ("dots", "…", Ord), ("cdots", "⋯", Ord), ("vdots", "⋮", Ord), ("ddots", "⋱", Ord),
    ("dotsc", "…", Ord), ("dotsb", "⋯", Ord), ("imath", "ı", Ord), ("jmath", "ȷ", Ord),
    // Binary operators
    ("pm", "±", Bin), ("mp", "∓", Bin), ("times", "×", Bin), ("div", "÷", Bin), ("cdot", "⋅", Bin), ("ast", "∗", Bin),
    ("circ", "∘", Bin), ("bullet", "∙", Bin), ("oplus", "⊕", Bin), ("ominus", "⊖", Bin), ("otimes", "⊗", Bin),
    ("odot", "⊙", Bin), ("cup", "∪", Bin), ("cap", "∩", Bin), ("sqcup", "⊔", Bin), ("sqcap", "⊓", Bin),
    ("vee", "∨", Bin), ("lor", "∨", Bin), ("wedge", "∧", Bin), ("land", "∧", Bin), ("setminus", "∖", Bin),
    ("diamond", "⋄", Bin), ("wr", "≀", Bin),
    // Relations
    ("le", "≤", Rel), ("leq", "≤", Rel), ("ge", "≥", Rel), ("geq", "≥", Rel), ("ne", "≠", Rel), ("neq", "≠", Rel),
    ("ll", "≪", Rel), ("gg", "≫", Rel), ("equiv", "≡", Rel), ("sim", "∼", Rel), ("simeq", "≃", Rel), ("approx", "≈", Rel),
    ("cong", "≅", Rel), ("propto", "∝", Rel), ("asymp", "≍", Rel), ("doteq", "≐", Rel), ("in", "∈", Rel), ("ni", "∋", Rel),
    ("notin", "∉", Rel), ("subset", "⊂", Rel), ("supset", "⊃", Rel), ("subseteq", "⊆", Rel), ("supseteq", "⊇", Rel),
    ("subsetneq", "⊊", Rel), ("supsetneq", "⊋", Rel), ("prec", "≺", Rel), ("succ", "≻", Rel), ("preceq", "⪯", Rel),
    ("succeq", "⪰", Rel), ("perp", "⟂", Rel), ("parallel", "∥", Rel), ("mid", "∣", Rel), ("nmid", "∤", Rel),
    ("vdash", "⊢", Rel), ("dashv", "⊣", Rel), ("models", "⊨", Rel), ("lesssim", "≲", Rel), ("gtrsim", "≳", Rel),
    ("triangleq", "≜", Rel), ("coloneqq", "≔", Rel), ("iff", "⟺", Rel), ("implies", "⟹", Rel), ("impliedby", "⟸", Rel),
    ("to", "→", Rel), ("rightarrow", "→", Rel), ("leftarrow", "←", Rel), ("gets", "←", Rel), ("leftrightarrow", "↔", Rel),
    ("Rightarrow", "⇒", Rel), ("Leftarrow", "⇐", Rel), ("Leftrightarrow", "⇔", Rel), ("longrightarrow", "⟶", Rel),
    ("longleftarrow", "⟵", Rel), ("Longrightarrow", "⟹", Rel), ("mapsto", "↦", Rel), ("hookrightarrow", "↪", Rel),
    ("uparrow", "↑", Rel), ("downarrow", "↓", Rel), ("nearrow", "↗", Rel), ("searrow", "↘", Rel),
    ("rightharpoonup", "⇀", Rel), ("rightleftharpoons", "⇌", Rel), ("leadsto", "⇝", Rel),
    // Large operators
    ("sum", "∑", Op), ("prod", "∏", Op), ("coprod", "∐", Op), ("int", "∫", Op), ("iint", "∬", Op), ("iiint", "∭", Op),
    ("oint", "∮", Op), ("bigcup", "⋃", Op), ("bigcap", "⋂", Op), ("bigvee", "⋁", Op), ("bigwedge", "⋀", Op),
    ("bigoplus", "⨁", Op), ("bigotimes", "⨂", Op), ("bigsqcup", "⨆", Op),
    // Delimiters
    ("langle", "⟨", Open), ("rangle", "⟩", Close), ("lfloor", "⌊", Open), ("rfloor", "⌋", Close), ("lceil", "⌈", Open),
    ("rceil", "⌉", Close), ("lbrace", "{", Open), ("rbrace", "}", Close), ("lvert", "|", Open), ("rvert", "|", Close),
    ("lVert", "‖", Open), ("rVert", "‖", Close), ("vert", "|", Ord), ("Vert", "‖", Ord), ("backslash", "\\", Ord),
    ("colon", ":", Punct),
];

pub const FUNCS: &[(&str, &str, bool)] = &[
    ("sin", "sin", false), ("cos", "cos", false), ("tan", "tan", false), ("sec", "sec", false), ("csc", "csc", false),
    ("cot", "cot", false), ("arcsin", "arcsin", false), ("arccos", "arccos", false), ("arctan", "arctan", false),
    ("sinh", "sinh", false), ("cosh", "cosh", false), ("tanh", "tanh", false), ("exp", "exp", false),
    ("log", "log", false), ("ln", "ln", false), ("lg", "lg", false), ("det", "det", true), ("dim", "dim", false),
    ("ker", "ker", false), ("hom", "hom", false), ("arg", "arg", false), ("deg", "deg", false), ("gcd", "gcd", true),
    ("lim", "lim", true), ("limsup", "lim sup", true), ("liminf", "lim inf", true), ("max", "max", true),
    ("min", "min", true), ("sup", "sup", true), ("inf", "inf", true), ("Pr", "Pr", true),
];

pub fn symbol(name: &str) -> Option<(&'static str, Class)> {
    SYMBOLS.iter().find(|s| s.0 == name).map(|s| (s.1, s.2))
}

pub fn func(name: &str) -> Option<(&'static str, bool)> {
    FUNCS.iter().find(|s| s.0 == name).map(|s| (s.1, s.2))
}

/// Class of a character typed directly.
pub fn char_class(c: char) -> Class {
    match c {
        '+' | '−' | '*' | '×' | '·' | '⋅' | '÷' | '±' => Bin,
        '=' | '<' | '>' | ':' | '≤' | '≥' | '≠' | '≈' | '∈' | '→' | '∼' => Rel,
        '(' | '[' => Open,
        ')' | ']' => Close,
        ',' | ';' => Punct,
        _ => SYMBOLS.iter().find(|s| s.1.chars().eq([c])).map_or(Ord, |s| s.2),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Variant {
    Normal,
    Upright,
    Bold,
    BoldItalic,
    Italic,
    Bb,
    Cal,
    Frak,
    Sans,
    Mono,
}

/// Map a character into a mathematical alphabet. Returns the character and
/// whether it should be kept upright.
pub fn styled(c: char, v: Variant) -> (char, bool) {
    use Variant::*;
    let offset = |upper: u32, lower: u32, digit: Option<u32>| -> char {
        let code = match c {
            'A'..='Z' => upper + (c as u32 - 'A' as u32),
            'a'..='z' => lower + (c as u32 - 'a' as u32),
            '0'..='9' => match digit {
                Some(d) => d + (c as u32 - '0' as u32),
                None => c as u32,
            },
            _ => c as u32,
        };
        char::from_u32(code).unwrap_or(c)
    };
    match v {
        Normal => (c, false),
        Italic => (c, false),
        Upright => (c, true),
        Bold => match c {
            'α'..='ω' => (char::from_u32(0x1D6C2 + (c as u32 - 'α' as u32)).unwrap_or(c), true),
            'Α'..='Ω' => (char::from_u32(0x1D6A8 + (c as u32 - 'Α' as u32)).unwrap_or(c), true),
            _ => (offset(0x1D400, 0x1D41A, Some(0x1D7CE)), true),
        },
        BoldItalic => match c {
            'α'..='ω' => (char::from_u32(0x1D736 + (c as u32 - 'α' as u32)).unwrap_or(c), true),
            'Α'..='Ω' => (char::from_u32(0x1D71C + (c as u32 - 'Α' as u32)).unwrap_or(c), true),
            '0'..='9' => (offset(0, 0, Some(0x1D7CE)), true),
            _ => (offset(0x1D468, 0x1D482, None), true),
        },
        Bb => {
            let m = match c {
                'C' => 'ℂ',
                'H' => 'ℍ',
                'N' => 'ℕ',
                'P' => 'ℙ',
                'Q' => 'ℚ',
                'R' => 'ℝ',
                'Z' => 'ℤ',
                '1' => '𝟙',
                _ => offset(0x1D538, 0x1D552, Some(0x1D7D8)),
            };
            (m, true)
        }
        Cal => {
            let m = match c {
                'B' => 'ℬ',
                'E' => 'ℰ',
                'F' => 'ℱ',
                'H' => 'ℋ',
                'I' => 'ℐ',
                'L' => 'ℒ',
                'M' => 'ℳ',
                'R' => 'ℛ',
                'e' => 'ℯ',
                'g' => 'ℊ',
                'o' => 'ℴ',
                _ => offset(0x1D49C, 0x1D4B6, None),
            };
            (m, true)
        }
        Frak => {
            let m = match c {
                'C' => 'ℭ',
                'H' => 'ℌ',
                'I' => 'ℑ',
                'R' => 'ℜ',
                'Z' => 'ℨ',
                _ => offset(0x1D504, 0x1D51E, None),
            };
            (m, true)
        }
        Sans => (offset(0x1D5A0, 0x1D5BA, Some(0x1D7E2)), true),
        Mono => (offset(0x1D670, 0x1D68A, Some(0x1D7F6)), true),
    }
}

/// Every command name the parser accepts, for "did you mean" and the docs.
pub const STRUCTURE: &[&str] = &[
    "frac", "dfrac", "tfrac", "binom", "sqrt", "left", "right", "middle", "text", "mathrm", "mathbf", "mathbb", "mathcal", "mathscr",
    "mathfrak", "mathsf", "mathtt", "mathit", "boldsymbol", "bm", "operatorname", "hat", "widehat", "tilde",
    "widetilde", "bar", "vec", "dot", "ddot", "breve", "check", "acute", "grave", "overline", "underline",
    "overbrace", "underbrace", "overset", "underset", "stackrel", "substack", "boxed", "begin", "end", "limits",
    "nolimits", "displaystyle", "textstyle", "quad", "qquad", "big", "Big", "bigg", "Bigg", "key", "not", "bigl",
    "bigr", "Bigl", "Bigr", "biggl", "biggr", "Biggl", "Biggr", "textbf", "textit", "textrm", "pmod", "bmod", "hspace",
];
