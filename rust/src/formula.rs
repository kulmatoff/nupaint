// A small scalar language for data packs. Projects can contain these formulas,
// so parsing and evaluation must be bounded and independent of Godot scripts.
use serde_json::Value;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Op {
    Constant(f32),
    Input(usize),
    Add,
    Sub,
    Mul,
    Div,
    Neg,
    Sin,
    Cos,
    Abs,
    Sqrt,
    Floor,
    Fract,
    Min,
    Max,
    Step,
    Clamp,
    Noise,
}
#[derive(Clone, PartialEq, Debug)]
pub(crate) struct Formula(Vec<Op>);

struct Parser<'a> {
    rest: &'a str,
    names: &'a [&'a str],
    code: Vec<Op>,
}
impl Parser<'_> {
    fn take(&mut self, token: &str) -> bool {
        self.rest = self.rest.trim_start();
        if let Some(s) = self.rest.strip_prefix(token) {
            self.rest = s;
            true
        } else {
            false
        }
    }
    fn parse(&mut self, prec: u8, depth: u8) -> Option<()> {
        use Op::*;
        if depth > 16 || self.code.len() >= 64 {
            return None;
        }
        if self.take("-") {
            self.parse(3, depth + 1)?;
            self.code.push(Neg);
        } else if self.take("(") {
            self.parse(0, depth + 1)?;
            if !self.take(")") {
                return None;
            }
        } else {
            let n = self
                .rest
                .bytes()
                .take_while(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_'))
                .count();
            if n == 0 {
                return None;
            }
            let (word, tail) = self.rest.split_at(n);
            self.rest = tail;
            let op = if let Ok(v) = word.parse::<f32>() {
                if !v.is_finite() {
                    return None;
                }
                Constant(v)
            } else if word == "pi" {
                Constant(std::f32::consts::PI)
            } else if self.take("(") {
                let (op, args) = match word {
                    "sin" => (Sin, 1),
                    "cos" => (Cos, 1),
                    "abs" => (Abs, 1),
                    "sqrt" => (Sqrt, 1),
                    "floor" => (Floor, 1),
                    "fract" => (Fract, 1),
                    "sat" => (Clamp, 1),
                    "min" => (Min, 2),
                    "max" => (Max, 2),
                    "step" => (Step, 2),
                    "noise" => (Noise, 2),
                    _ => return None,
                };
                for i in 0..args {
                    if i > 0 && !self.take(",") {
                        return None;
                    }
                    self.parse(0, depth + 1)?;
                }
                if !self.take(")") {
                    return None;
                }
                op
            } else {
                Input(self.names.iter().position(|&n| n == word)?)
            };
            self.code.push(op);
        }
        loop {
            let (op, p) = match self.rest.trim_start().as_bytes().first() {
                Some(b'+') => (Add, 1),
                Some(b'-') => (Sub, 1),
                Some(b'*') => (Mul, 2),
                Some(b'/') => (Div, 2),
                _ => break,
            };
            if p <= prec {
                break;
            }
            self.rest = &self.rest.trim_start()[1..];
            self.parse(p, depth + 1)?;
            self.code.push(op);
        }
        Some(())
    }
}
impl Formula {
    pub(crate) fn read(spec: &Value, key: &str, fallback: &str, names: &[&str]) -> Option<Self> {
        let rest = match spec.get(key) {
            Some(v) => v.as_str()?,
            None => fallback,
        };
        if rest.len() > 512 {
            return None;
        }
        let mut p = Parser {
            rest,
            names,
            code: Vec::new(),
        };
        p.parse(0, 0)?;
        (p.rest.trim().is_empty() && p.code.len() <= 64).then_some(Self(p.code))
    }
    pub(crate) fn uses(&self, index: usize) -> bool {
        self.0.contains(&Op::Input(index))
    }
    pub(crate) fn eval(&self, input: &[f32]) -> f32 {
        use Op::*;
        let mut stack = [0.; 20];
        let mut n = 0;
        for &op in &self.0 {
            match op {
                Input(i) => {
                    stack[n] = input[i];
                    n += 1;
                }
                Constant(v) => {
                    stack[n] = v;
                    n += 1;
                }
                Add | Sub | Mul | Div | Min | Max | Step | Noise => {
                    n -= 1;
                    let (a, b) = (stack[n - 1], stack[n]);
                    stack[n - 1] = match op {
                        Add => a + b,
                        Sub => a - b,
                        Mul => a * b,
                        Div => {
                            if b.abs() > 0.000001 {
                                a / b
                            } else {
                                0.
                            }
                        }
                        Min => a.min(b),
                        Max => a.max(b),
                        Step => {
                            if b >= a {
                                1.
                            } else {
                                0.
                            }
                        }
                        _ => {
                            let z = (a * 12.9898 + b * 78.233).sin() * 43758.547;
                            z - z.floor()
                        }
                    };
                }
                _ => {
                    let a = stack[n - 1];
                    stack[n - 1] = match op {
                        Sin => a.sin(),
                        Cos => a.cos(),
                        Neg => -a,
                        Abs => a.abs(),
                        Sqrt => a.max(0.).sqrt(),
                        Floor => a.floor(),
                        Fract => a - a.floor(),
                        _ => a.clamp(0., 1.),
                    };
                }
            }
        }
        if stack[0].is_finite() { stack[0] } else { 0. }
    }
}
#[derive(Clone, PartialEq)]
pub(crate) struct Shader {
    pub source: String,
    pub name: String,
    pub timed: bool,
    pub labels: [Option<String>; 3],
    channels: [Option<Formula>; 4],
    uv: Option<[Formula; 2]>,
}
impl Shader {
    pub fn compile(source: &str) -> Option<Self> {
        if source.len() > 8192 {
            return None;
        }
        let v: Value = serde_json::from_str(source).ok()?;
        let name = v["name"].as_str()?;
        if name.is_empty() || name.chars().count() > 40 || name.chars().any(char::is_control) {
            return None;
        }
        let inputs = ["x", "y", "time", "p", "q", "s", "r", "g", "b", "a"];
        let mut channels = [None, None, None, None];
        for (i, key) in ["r", "g", "b", "a"].iter().enumerate() {
            if v.get(key).is_some() {
                channels[i] = Some(Formula::read(&v, key, "", &inputs)?);
            }
        }
        let uv = if v.get("u").is_some() || v.get("v").is_some() {
            Some([
                Formula::read(&v, "u", "x", &inputs[..6])?,
                Formula::read(&v, "v", "y", &inputs[..6])?,
            ])
        } else {
            None
        };
        if channels.iter().all(Option::is_none) && uv.is_none() {
            return None;
        }
        let uses = |index| {
            channels
                .iter()
                .flatten()
                .chain(uv.iter().flatten())
                .any(|f| f.uses(index))
        };
        let timed = uses(2);
        let mut labels = [None, None, None];
        for (i, key) in ["p", "q", "s"].iter().enumerate() {
            if !uses(3 + i) {
                continue;
            }
            let name = match v["labels"].get(*key) {
                Some(text) => text.as_str()?.to_owned(),
                None => key.to_uppercase(),
            };
            if name.trim().is_empty()
                || name.chars().count() > 16
                || name.chars().any(char::is_control)
            {
                return None;
            }
            labels[i] = Some(name);
        }
        Some(Self {
            source: source.into(),
            name: name.into(),
            channels,
            uv,
            timed,
            labels,
        })
    }
    pub fn render(&self, data: &mut [u8], w: usize, h: usize, time: f32, v: [f32; 4]) {
        let mix = (v[0] * 0.01).clamp(0., 1.);
        if mix == 0. {
            return;
        }
        let src = self.uv.as_ref().map(|_| data.to_vec());
        let mut vars = [
            0.,
            0.,
            time,
            v[1] * 0.01,
            v[2] * 0.01,
            v[3] * 0.01,
            0.,
            0.,
            0.,
            0.,
        ];
        for (i, pixel) in data.chunks_exact_mut(4).enumerate() {
            vars[0] = (i % w) as f32 + 0.5;
            vars[0] /= w as f32;
            vars[1] = (i / w) as f32 + 0.5;
            vars[1] /= h as f32;
            let sample = if let (Some(uv), Some(bytes)) = (&self.uv, &src) {
                let x = ((uv[0].eval(&vars) * w as f32) as usize).min(w - 1);
                let y = ((uv[1].eval(&vars) * h as f32) as usize).min(h - 1);
                &bytes[(y * w + x) * 4..][..4]
            } else {
                &*pixel
            };
            for j in 0..4 {
                vars[6 + j] = sample[j] as f32 / 255.;
            }
            for j in 0..4 {
                let c = self.channels[j]
                    .as_ref()
                    .map_or(vars[6 + j], |f| f.eval(&vars))
                    .clamp(0., 1.);
                pixel[j] = (pixel[j] as f32 * (1. - mix) + 255. * mix * c).round() as u8;
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parser_bounds_and_math() {
        let parse = |text: &str| Formula::read(&Value::Null, "", text, &["x"]);
        assert_eq!(parse("1+2*min(3, -x)").unwrap().eval(&[-4.]), 7.);
        for text in [
            "unknown",
            "cos()",
            "1/",
            "",
            "a.b()",
            "sqrt(1,2)",
            &"-".repeat(1000),
            &"1+".repeat(120),
        ] {
            assert!(parse(text).is_none());
        }
    }
    #[test]
    fn shader_wraps_no_external_resources() {
        let s = Shader::compile(r#"{"name":"Flip","u":"1-x","r":"g","g":"r"}"#).unwrap();
        let mut p = [1, 2, 3, 4, 5, 6, 7, 8];
        s.render(&mut p, 2, 1, 0., [100.; 4]);
        assert_eq!(p, [6, 5, 7, 8, 2, 1, 3, 4]);
    }
}
