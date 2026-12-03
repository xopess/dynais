/// Safe recursive-descent arithmetic evaluator (`+`, `-`, `*`, `/`, `%`, parentheses)
/// Zero dynamic code execution, strict length & recursion depth bounds.
pub fn safe_eval_math(expr: &str) -> Option<f64> {
    let trimmed = expr.trim();
    if trimmed.is_empty() || trimmed.len() > 80 {
        return None;
    }
    if trimmed.contains("**") || trimmed.contains("//") {
        return None;
    }
    if !trimmed
        .chars()
        .all(|c| c.is_ascii_digit() || matches!(c, '+' | '-' | '*' | '/' | '(' | ')' | '.' | '%' | ' ' | '\t'))
    {
        return None;
    }
    if !trimmed.chars().any(|c| matches!(c, '+' | '-' | '*' | '/' | '%')) {
        return None;
    }

    let mut parser = Parser {
        bytes: trimmed.as_bytes(),
        pos: 0,
    };
    let val = parser.parse_expr(0)?;
    parser.skip_ws();
    if parser.pos != parser.bytes.len() || !val.is_finite() || val.abs() > 1e18 {
        return None;
    }
    Some(val)
}

pub fn format_math_value(val: f64) -> String {
    if (val - val.round()).abs() < 1e-9 && val.abs() < 9e15 {
        format!("{}", val.round() as i64)
    } else {
        let s = format!("{:.6}", val);
        s.trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

struct Parser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_expr(&mut self, depth: usize) -> Option<f64> {
        if depth > 24 {
            return None;
        }
        let mut left = self.parse_term(depth + 1)?;
        loop {
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                break;
            }
            let op = self.bytes[self.pos];
            if op != b'+' && op != b'-' {
                break;
            }
            self.pos += 1;
            let right = self.parse_term(depth + 1)?;
            left = if op == b'+' { left + right } else { left - right };
            if !left.is_finite() || left.abs() > 1e18 {
                return None;
            }
        }
        Some(left)
    }

    fn parse_term(&mut self, depth: usize) -> Option<f64> {
        if depth > 24 {
            return None;
        }
        let mut left = self.parse_factor(depth + 1)?;
        loop {
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                break;
            }
            let op = self.bytes[self.pos];
            if op != b'*' && op != b'/' && op != b'%' {
                break;
            }
            self.pos += 1;
            let right = self.parse_factor(depth + 1)?;
            if (op == b'/' || op == b'%') && right.abs() < 1e-15 {
                return None;
            }
            left = match op {
                b'*' => left * right,
                b'/' => left / right,
                b'%' => left.rem_euclid(right),
                _ => unreachable!(),
            };
            if !left.is_finite() || left.abs() > 1e18 {
                return None;
            }
        }
        Some(left)
    }

    fn parse_factor(&mut self, depth: usize) -> Option<f64> {
        if depth > 24 {
            return None;
        }
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return None;
        }
        let b = self.bytes[self.pos];
        if b == b'+' {
            self.pos += 1;
            return self.parse_factor(depth + 1);
        }
        if b == b'-' {
            self.pos += 1;
            return self.parse_factor(depth + 1).map(|v| -v);
        }
        if b == b'(' {
            self.pos += 1;
            let inner = self.parse_expr(depth + 1)?;
            self.skip_ws();
            if self.pos >= self.bytes.len() || self.bytes[self.pos] != b')' {
                return None;
            }
            self.pos += 1;
            return Some(inner);
        }
        let start = self.pos;
        let mut seen_dot = false;
        while self.pos < self.bytes.len() {
            let ch = self.bytes[self.pos];
            if ch.is_ascii_digit() {
                self.pos += 1;
            } else if ch == b'.' && !seen_dot {
                seen_dot = true;
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == start {
            return None;
        }
        let s = std::str::from_utf8(&self.bytes[start..self.pos]).ok()?;
        let val: f64 = s.parse().ok()?;
        if val.abs() > 1e15 {
            return None;
        }
        Some(val)
    }
}
