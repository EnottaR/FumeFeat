use std::sync::LazyLock;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    None,
    Children(Vec<KeyValue>),
    String(String),
    Int32(i32),
    Float32(f32),
    UInt64(u64),
    Raw32(u32),
}

#[derive(Debug, Clone, PartialEq)]
pub struct KeyValue {
    pub name: String,
    pub value: Value,
}

static INVALID: LazyLock<KeyValue> = LazyLock::new(|| KeyValue { name: String::new(), value: Value::None });

const T_NONE: u8 = 0;
const T_STRING: u8 = 1;
const T_INT32: u8 = 2;
const T_FLOAT32: u8 = 3;
const T_POINTER: u8 = 4;
const T_WSTRING: u8 = 5;
const T_COLOR: u8 = 6;
const T_UINT64: u8 = 7;
const T_END: u8 = 8;

#[derive(Debug)]
pub struct ParseError(pub String);

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

struct Reader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], ParseError> {
        if self.pos + n > self.data.len() {
            return Err(ParseError(tr!("unexpected end of file at offset {}", "fine file inattesa all'offset {}", self.pos)));
        }
        let s = &self.data[self.pos..self.pos + n];
        self.pos += n;
        Ok(s)
    }
    fn u8(&mut self) -> Result<u8, ParseError> {
        Ok(self.take(1)?[0])
    }
    fn arr4(&mut self) -> Result<[u8; 4], ParseError> {
        Ok(self.take(4)?.try_into().unwrap())
    }
    fn cstr(&mut self) -> Result<String, ParseError> {
        let rest = &self.data[self.pos..];
        let len = rest
            .iter()
            .position(|&b| b == 0)
            .ok_or_else(|| ParseError(tr!("unterminated string", "stringa non terminata")))?;
        let s = String::from_utf8_lossy(&rest[..len]).into_owned();
        self.pos += len + 1;
        Ok(s)
    }

    fn children(&mut self, depth: usize) -> Result<Vec<KeyValue>, ParseError> {
        if depth > 64 {
            return Err(ParseError(tr!("nesting too deep", "annidamento eccessivo")));
        }
        let mut out = Vec::new();
        loop {
            let ty = self.u8()?;
            if ty == T_END {
                return Ok(out);
            }
            let name = self.cstr()?;
            let value = match ty {
                T_NONE => Value::Children(self.children(depth + 1)?),
                T_STRING => Value::String(self.cstr()?),
                T_INT32 => Value::Int32(i32::from_le_bytes(self.arr4()?)),
                T_FLOAT32 => Value::Float32(f32::from_le_bytes(self.arr4()?)),
                T_POINTER | T_COLOR => Value::Raw32(u32::from_le_bytes(self.arr4()?)),
                T_UINT64 => Value::UInt64(u64::from_le_bytes(self.take(8)?.try_into().unwrap())),
                T_WSTRING => return Err(ParseError(tr!("wstring not supported", "wstring non supportato"))),
                other => return Err(ParseError(tr!("unknown type {other}", "tipo sconosciuto {other}"))),
            };
            out.push(KeyValue { name, value });
        }
    }
}

impl KeyValue {
    pub fn parse(data: &[u8]) -> Result<KeyValue, ParseError> {
        let mut r = Reader { data, pos: 0 };
        let children = r.children(0)?;
        if r.pos != data.len() {
            return Err(ParseError(tr!("trailing data after the end", "dati in eccesso dopo la fine")));
        }
        Ok(KeyValue { name: "<root>".into(), value: Value::Children(children) })
    }

    pub fn parse_text(text: &str) -> Option<KeyValue> {
        let mut open = vec![(String::new(), Vec::new())];
        let mut key: Option<String> = None;
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => {
                    let mut s = String::new();
                    loop {
                        match chars.next()? {
                            '"' => break,
                            '\\' => s.push(chars.next()?),
                            c => s.push(c),
                        }
                    }
                    match key.take() {
                        Some(name) => open.last_mut()?.1.push(KeyValue { name, value: Value::String(s) }),
                        None => key = Some(s),
                    }
                }
                '{' => open.push((key.take()?, Vec::new())),
                '}' => {
                    let (name, children) = open.pop()?;
                    open.last_mut()?.1.push(KeyValue { name, value: Value::Children(children) });
                }
                c if c.is_whitespace() => {}
                _ => return None,
            }
        }
        let (name, children) = open.pop()?;
        open.is_empty().then_some(KeyValue { name, value: Value::Children(children) })
    }

    pub fn valid(&self) -> bool {
        !matches!(self.value, Value::None)
    }

    pub fn children(&self) -> &[KeyValue] {
        match &self.value {
            Value::Children(c) => c,
            _ => &[],
        }
    }

    pub fn get(&self, key: &str) -> &KeyValue {
        self.children()
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(key))
            .unwrap_or(&INVALID)
    }

    pub fn as_str(&self) -> Option<String> {
        match &self.value {
            Value::None | Value::Children(_) => None,
            Value::String(s) => Some(s.clone()),
            Value::Int32(v) => Some(v.to_string()),
            Value::Float32(v) => Some(v.to_string()),
            Value::UInt64(v) => Some(v.to_string()),
            Value::Raw32(v) => Some(v.to_string()),
        }
    }

    pub fn as_string(&self, default: &str) -> String {
        self.as_str().unwrap_or_else(|| default.to_string())
    }

    pub fn as_i32(&self, default: i32) -> i32 {
        match &self.value {
            Value::String(s) => s.trim().parse().unwrap_or(default),
            Value::Int32(v) => *v,
            Value::Float32(v) => *v as i32,
            Value::UInt64(v) => (*v & 0xFFFF_FFFF) as u32 as i32,
            _ => default,
        }
    }

    pub fn as_bool(&self, default: bool) -> bool {
        match &self.value {
            Value::String(s) => s.trim().parse::<i32>().map(|v| v != 0).unwrap_or(default),
            Value::Int32(v) => *v != 0,
            Value::Float32(v) => (*v as i32) != 0,
            Value::UInt64(v) => *v != 0,
            _ => default,
        }
    }
}

#[cfg(test)]
pub fn write(children: &[KeyValue], out: &mut Vec<u8>) {
    for c in children {
        let ty = match &c.value {
            Value::Children(_) | Value::None => T_NONE,
            Value::String(_) => T_STRING,
            Value::Int32(_) => T_INT32,
            Value::Float32(_) => T_FLOAT32,
            Value::UInt64(_) => T_UINT64,
            Value::Raw32(_) => T_COLOR,
        };
        out.push(ty);
        out.extend_from_slice(c.name.as_bytes());
        out.push(0);
        match &c.value {
            Value::Children(ch) => write(ch, out),
            Value::None => out.push(T_END),
            Value::String(s) => {
                out.extend_from_slice(s.as_bytes());
                out.push(0)
            }
            Value::Int32(v) => out.extend_from_slice(&v.to_le_bytes()),
            Value::Float32(v) => out.extend_from_slice(&v.to_le_bytes()),
            Value::UInt64(v) => out.extend_from_slice(&v.to_le_bytes()),
            Value::Raw32(v) => out.extend_from_slice(&v.to_le_bytes()),
        }
    }
    out.push(T_END);
}
