//! A tiny JSON writer, so the GUI needs no serde (the engine crate stays
//! dependency-light). Output only: the server reads its parameters from the
//! query string.

use std::fmt::Write;

#[derive(Clone, Debug)]
pub enum J {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<J>),
    Obj(Vec<(String, J)>),
}

impl J {
    pub fn obj() -> J {
        J::Obj(Vec::new())
    }
    /// Builder: add a field to an object (panics on a non-object).
    pub fn set(mut self, k: &str, v: impl Into<J>) -> J {
        self.push(k, v);
        self
    }
    pub fn push(&mut self, k: &str, v: impl Into<J>) {
        match self {
            J::Obj(f) => f.push((k.to_string(), v.into())),
            _ => panic!("J::push on a non-object"),
        }
    }
    /// A number field of an object.
    pub fn get_f64(&self, k: &str) -> Option<f64> {
        match self {
            J::Obj(f) => f.iter().find(|(n, _)| n == k).and_then(|(_, v)| if let J::Num(x) = v { Some(*x) } else { None }),
            _ => None,
        }
    }
    pub fn arr<T: Into<J>>(it: impl IntoIterator<Item = T>) -> J {
        J::Arr(it.into_iter().map(Into::into).collect())
    }

    pub fn write(&self, out: &mut String) {
        match self {
            J::Null => out.push_str("null"),
            J::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            J::Num(x) => {
                if !x.is_finite() {
                    out.push_str("null");
                } else if x.fract() == 0.0 && x.abs() < 1e15 {
                    let _ = write!(out, "{}", *x as i64);
                } else {
                    let _ = write!(out, "{x}");
                }
            }
            J::Str(s) => write_str(s, out),
            J::Arr(a) => {
                out.push('[');
                for (i, v) in a.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    v.write(out);
                }
                out.push(']');
            }
            J::Obj(f) => {
                out.push('{');
                for (i, (k, v)) in f.iter().enumerate() {
                    if i > 0 {
                        out.push(',');
                    }
                    write_str(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
}

impl std::fmt::Display for J {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut s = String::new();
        self.write(&mut s);
        f.write_str(&s)
    }
}

fn write_str(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

impl From<bool> for J {
    fn from(b: bool) -> J {
        J::Bool(b)
    }
}
impl From<&str> for J {
    fn from(s: &str) -> J {
        J::Str(s.to_string())
    }
}
impl From<String> for J {
    fn from(s: String) -> J {
        J::Str(s)
    }
}
impl From<Vec<J>> for J {
    fn from(v: Vec<J>) -> J {
        J::Arr(v)
    }
}
impl<T: Into<J>> From<Option<T>> for J {
    fn from(o: Option<T>) -> J {
        o.map_or(J::Null, Into::into)
    }
}
macro_rules! num {
    ($($t:ty),*) => {$(
        impl From<$t> for J {
            fn from(x: $t) -> J { J::Num(x as f64) }
        }
    )*};
}
num!(u8, u16, u32, u64, usize, i8, i16, i32, i64, f32, f64);

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn writes() {
        let j = J::obj().set("a", 1u8).set("b", "x\"y\n").set("c", J::arr([1.5f64, 2.0])).set("d", None::<u8>);
        assert_eq!(j.to_string(), r#"{"a":1,"b":"x\"y\n","c":[1.5,2],"d":null}"#);
    }
}
