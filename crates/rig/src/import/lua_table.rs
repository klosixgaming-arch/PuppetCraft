use super::ImportError;

#[derive(Debug, Clone, PartialEq)]
pub enum LuaValue {
    Nil,
    Bool(bool),
    Number(f64),
    String(String),
    Table(LuaTable),
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct LuaTable {
    pub tag: Option<String>,
    pub entries: Vec<(Option<String>, LuaValue)>,
}

impl LuaValue {
    #[must_use]
    pub fn as_table(&self) -> Option<&LuaTable> {
        match self {
            Self::Table(t) => Some(t),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(s) => Some(s.as_str()),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Number(n) => Some(*n),
            _ => None,
        }
    }

    #[must_use]
    pub fn as_bool(&self) -> Option<bool> {
        match self {
            Self::Bool(b) => Some(*b),
            _ => None,
        }
    }
}

impl LuaTable {
    #[must_use]
    pub fn get(&self, key: &str) -> Option<&LuaValue> {
        self.entries.iter().find_map(|(k, v)| (k.as_deref() == Some(key)).then_some(v))
    }

    #[must_use]
    pub fn get_table(&self, key: &str) -> Option<&LuaTable> {
        self.get(key).and_then(LuaValue::as_table)
    }

    #[must_use]
    pub fn get_str(&self, key: &str) -> Option<&str> {
        self.get(key).and_then(LuaValue::as_str)
    }

    #[must_use]
    pub fn get_f64(&self, key: &str) -> Option<f64> {
        self.get(key).and_then(LuaValue::as_f64)
    }

    #[must_use]
    pub fn get_bool(&self, key: &str) -> Option<bool> {
        self.get(key).and_then(LuaValue::as_bool)
    }

    pub fn positional(&self) -> impl Iterator<Item = &LuaValue> {
        self.entries.iter().filter_map(|(k, v)| k.is_none().then_some(v))
    }

    pub fn keyed(&self) -> impl Iterator<Item = (&str, &LuaValue)> {
        self.entries.iter().filter_map(|(k, v)| k.as_deref().map(|key| (key, v)))
    }
}

/// Parse a serialized Lua-style value (e.g. `Puppet{ ... }` or `{ key = value }`).
pub fn parse_lua_value(input: &str) -> Result<LuaValue, ImportError> {
    let mut parser = Parser::new(input);
    parser.skip_ws();
    parser.parse_value()
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(input: &'a str) -> Self {
        Self { bytes: input.as_bytes(), pos: 0 }
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn skip_ws(&mut self) {
        while let Some(b) = self.peek() {
            if b.is_ascii_whitespace() {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<LuaValue, ImportError> {
        self.skip_ws();
        let b = self.peek().ok_or_else(|| ImportError::InvalidMetadata("unexpected EOF".to_owned()))?;
        match b {
            b'{' => self.parse_table(None).map(LuaValue::Table),
            b'"' => self.parse_string().map(LuaValue::String),
            b'-' | b'0'..=b'9' => self.parse_number().map(LuaValue::Number),
            _ if is_ident_start(b) => {
                let ident = self.parse_ident()?;
                self.skip_ws();
                if self.peek() == Some(b'{') {
                    return self.parse_table(Some(ident)).map(LuaValue::Table);
                }
                match ident.as_str() {
                    "true" => Ok(LuaValue::Bool(true)),
                    "false" => Ok(LuaValue::Bool(false)),
                    "nil" => Ok(LuaValue::Nil),
                    _ => Ok(LuaValue::String(ident)),
                }
            }
            other => Err(ImportError::InvalidMetadata(format!("unexpected byte 0x{other:02x} at offset {}", self.pos))),
        }
    }

    fn parse_table(&mut self, tag: Option<String>) -> Result<LuaTable, ImportError> {
        self.expect_byte(b'{')?;
        let mut entries = Vec::new();
        loop {
            self.skip_ws();
            if self.peek() == Some(b'}') {
                self.pos += 1;
                break;
            }
            if self.peek().is_none() {
                return Err(ImportError::InvalidMetadata("unterminated table".to_owned()));
            }

            if self.peek() == Some(b'[') {
                self.pos += 1;
                self.skip_ws();
                let key_val = self.parse_value()?;
                self.skip_ws();
                self.expect_byte(b']')?;
                self.skip_ws();
                self.expect_byte(b'=')?;
                let val = self.parse_value()?;
                let key = match key_val {
                    LuaValue::String(s) => s,
                    LuaValue::Number(n) => n.to_string(),
                    _ => String::new(),
                };
                entries.push((Some(key), val));
            } else {
                let saved = self.pos;
                let maybe_key = if self.peek().is_some_and(is_ident_start) {
                    let ident = self.parse_ident()?;
                    self.skip_ws();
                    if self.peek() == Some(b'=') {
                        self.pos += 1;
                        Some(ident)
                    } else {
                        self.pos = saved;
                        None
                    }
                } else {
                    None
                };
                let val = self.parse_value()?;
                entries.push((maybe_key, val));
            }

            self.skip_ws();
            if matches!(self.peek(), Some(b',' | b';')) {
                self.pos += 1;
            }
        }
        Ok(LuaTable { tag, entries })
    }

    fn parse_string(&mut self) -> Result<String, ImportError> {
        self.expect_byte(b'"')?;
        let mut out = Vec::new();
        while let Some(b) = self.peek() {
            self.pos += 1;
            match b {
                b'"' => return Ok(String::from_utf8_lossy(&out).into_owned()),
                b'\\' => {
                    let esc = self.peek().ok_or_else(|| ImportError::InvalidMetadata("unterminated escape".to_owned()))?;
                    self.pos += 1;
                    match esc {
                        b'n' => out.push(b'\n'),
                        b'r' => out.push(b'\r'),
                        b't' => out.push(b'\t'),
                        b'"' => out.push(b'"'),
                        b'\\' => out.push(b'\\'),
                        other => out.push(other),
                    }
                }
                other => out.push(other),
            }
        }
        Err(ImportError::InvalidMetadata("unterminated string".to_owned()))
    }

    fn parse_number(&mut self) -> Result<f64, ImportError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() || matches!(b, b'.' | b'e' | b'E' | b'+' | b'-') {
                if (b == b'+' || b == b'-') && !matches!(self.bytes.get(self.pos.saturating_sub(1)), Some(b'e' | b'E')) {
                    break;
                }
                self.pos += 1;
            } else {
                break;
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|e| ImportError::InvalidMetadata(e.to_string()))?;
        text.parse::<f64>().map_err(|_| ImportError::InvalidMetadata(format!("invalid number '{text}'")))
    }

    fn parse_ident(&mut self) -> Result<String, ImportError> {
        let start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_alphanumeric() || b == b'_' {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return Err(ImportError::InvalidMetadata(format!("expected identifier at offset {}", self.pos)));
        }
        Ok(String::from_utf8_lossy(&self.bytes[start..self.pos]).into_owned())
    }

    fn expect_byte(&mut self, expected: u8) -> Result<(), ImportError> {
        match self.peek() {
            Some(b) if b == expected => {
                self.pos += 1;
                Ok(())
            }
            _ => Err(ImportError::InvalidMetadata(format!("expected '{}' at offset {}", expected as char, self.pos))),
        }
    }
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}
