//! Lógica de cálculo independiente de la interfaz gráfica.

const MAX_DIGITS: usize = 14;
const MAX_HISTORY: usize = 50;

#[derive(Clone, Copy, Debug)]
enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
}

impl Operator {
    fn symbol(self) -> &'static str {
        match self {
            Self::Add => "+",
            Self::Subtract => "−",
            Self::Multiply => "×",
            Self::Divide => "÷",
        }
    }

    fn apply(self, left: f64, right: f64) -> Result<f64, &'static str> {
        if matches!(self, Self::Divide) && right == 0.0 {
            return Err("No se puede dividir entre cero");
        }

        let result = match self {
            Self::Add => left + right,
            Self::Subtract => left - right,
            Self::Multiply => left * right,
            Self::Divide => left / right,
        };

        if result.is_finite() {
            Ok(result)
        } else {
            Err("Resultado fuera de rango")
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum EntryState {
    Typing,
    AwaitingOperand,
    Result,
    UnaryResult,
}

pub struct HistoryEntry {
    pub expression: String,
    pub result: String,
}

pub struct Calculator {
    pub display: String,
    pub expression: String,
    pub error: Option<&'static str>,
    pub history: Vec<HistoryEntry>,
    pending: Option<(f64, Operator)>,
    state: EntryState,
}

impl Default for Calculator {
    fn default() -> Self {
        Self {
            display: "0".to_owned(),
            expression: String::new(),
            error: None,
            history: Vec::new(),
            pending: None,
            state: EntryState::Typing,
        }
    }
}

impl Calculator {
    /// Punto de entrada común para los botones y el teclado.
    pub fn press(&mut self, key: &str) {
        match key {
            "C" => self.clear(),
            "DEL" => self.backspace(),
            "." | "," => self.decimal(),
            "±" => self.toggle_sign(),
            "%" => self.percent(),
            "+" => self.set_operator(Operator::Add),
            "-" | "−" => self.set_operator(Operator::Subtract),
            "*" | "×" => self.set_operator(Operator::Multiply),
            "/" | "÷" => self.set_operator(Operator::Divide),
            "=" => self.equals(),
            "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" => {
                self.digit(key)
            }
            _ => {}
        }
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    pub fn recall(&mut self, value: &str) {
        self.clear();
        self.display = value.to_owned();
        self.state = EntryState::Result;
    }

    fn clear(&mut self) {
        self.display = "0".to_owned();
        self.expression.clear();
        self.error = None;
        self.pending = None;
        self.state = EntryState::Typing;
    }

    fn value(&self) -> f64 {
        self.display.parse().unwrap_or(0.0)
    }

    fn start_entry(&mut self) {
        if self.error.is_some() {
            self.clear();
        }
        if self.state != EntryState::Typing {
            self.display = "0".to_owned();
            if self.pending.is_none() {
                self.expression.clear();
            }
            self.state = EntryState::Typing;
        }
    }

    fn digit(&mut self, digit: &str) {
        self.start_entry();
        if self.display == "0" {
            self.display = digit.to_owned();
        } else if self.display == "-0" {
            self.display = format!("-{digit}");
        } else if self.display.bytes().filter(|b| b.is_ascii_digit()).count() < MAX_DIGITS {
            self.display.push_str(digit);
        }
    }

    fn decimal(&mut self) {
        self.start_entry();
        if !self.display.contains('.') {
            self.display.push('.');
        }
    }

    fn backspace(&mut self) {
        if self.error.is_some() {
            self.clear();
            return;
        }
        if self.state == EntryState::AwaitingOperand {
            return;
        }
        self.start_entry();
        self.display.pop();
        if self.display.is_empty() || self.display == "-" {
            self.display = "0".to_owned();
        }
    }

    fn toggle_sign(&mut self) {
        if self.error.is_some() {
            return;
        }
        if self.state == EntryState::AwaitingOperand {
            self.start_entry();
        }
        if self.state == EntryState::Typing {
            if self.display.starts_with('-') {
                self.display.remove(0);
            } else {
                self.display.insert(0, '-');
            }
        } else {
            self.display = format_number(-self.value());
        }
    }

    // Porcentaje simple: convierte x en x / 100.
    fn percent(&mut self) {
        if self.error.is_some() || self.state == EntryState::AwaitingOperand {
            return;
        }
        self.display = format_number(self.value() / 100.0);
        self.state = EntryState::UnaryResult;
    }

    fn set_operator(&mut self, operator: Operator) {
        if self.error.is_some() {
            return;
        }

        // Si aún no se ingresó otro número, solo se cambia el operador.
        let left = if let Some((left, previous)) = self.pending {
            if self.state == EntryState::AwaitingOperand {
                left
            } else {
                match self.calculate(left, previous, self.value()) {
                    Some(value) => value,
                    None => return,
                }
            }
        } else {
            self.value()
        };

        self.pending = Some((left, operator));
        self.expression = format!("{} {}", format_number(left), operator.symbol());
        self.display = format_number(left);
        self.state = EntryState::AwaitingOperand;
    }

    fn equals(&mut self) {
        if self.error.is_some() || self.state == EntryState::AwaitingOperand {
            return;
        }
        if let Some((left, operator)) = self.pending.take() {
            self.calculate(left, operator, self.value());
        }
    }

    fn calculate(&mut self, left: f64, operator: Operator, right: f64) -> Option<f64> {
        self.expression = format!(
            "{} {} {} =",
            format_number(left),
            operator.symbol(),
            format_number(right)
        );
        self.pending = None;
        self.state = EntryState::Result;

        match operator.apply(left, right) {
            Ok(value) => {
                self.display = format_number(value);
                self.history.push(HistoryEntry {
                    expression: self.expression.clone(),
                    result: self.display.clone(),
                });
                if self.history.len() > MAX_HISTORY {
                    self.history.remove(0);
                }
                Some(value)
            }
            Err(message) => {
                self.error = Some(message);
                self.display = "Error".to_owned();
                None
            }
        }
    }
}

// Evita artefactos habituales de f64 como 0.30000000000000004 y mantiene
// legibles los números muy pequeños o muy grandes.
fn format_number(value: f64) -> String {
    if value == 0.0 {
        return "0".to_owned();
    }
    let abs = value.abs();
    if abs >= 1e12 || abs < 1e-9 {
        return format!("{value:.9e}");
    }
    let text = format!("{value:.12}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn enter(calc: &mut Calculator, keys: &[&str]) {
        for key in keys {
            calc.press(key);
        }
    }

    #[test]
    fn four_operations() {
        for (op, expected) in [("+", "12"), ("-", "6"), ("*", "27"), ("/", "3")] {
            let mut calc = Calculator::default();
            enter(&mut calc, &["9", op, "3", "="]);
            assert_eq!(calc.display, expected);
            assert_eq!(calc.history.len(), 1);
        }
    }

    #[test]
    fn decimals_are_readable() {
        let mut calc = Calculator::default();
        enter(&mut calc, &["0", ".", "1", "+", ".", "2", "="]);
        assert_eq!(calc.display, "0.3");
    }

    #[test]
    fn division_by_zero_recovers_on_input() {
        let mut calc = Calculator::default();
        enter(&mut calc, &["8", "/", "0", "="]);
        assert_eq!(calc.display, "Error");
        assert!(calc.error.is_some());
        calc.press("4");
        assert_eq!(calc.display, "4");
        assert!(calc.error.is_none());
    }

    #[test]
    fn operator_replacement_and_chaining() {
        let mut calc = Calculator::default();
        enter(&mut calc, &["2", "+", "*", "3", "+", "4", "="]);
        assert_eq!(calc.display, "10");
        assert_eq!(calc.history.len(), 2);
    }

    #[test]
    fn negative_operand_and_backspace() {
        let mut calc = Calculator::default();
        enter(&mut calc, &["8", "+", "±", "3", "9", "DEL", "="]);
        assert_eq!(calc.display, "5");
    }

    #[test]
    fn percent_and_new_input_after_result() {
        let mut calc = Calculator::default();
        enter(&mut calc, &["5", "0", "%"]);
        assert_eq!(calc.display, "0.5");
        calc.press("7");
        assert_eq!(calc.display, "7");
    }

    #[test]
    fn clear_preserves_history_and_recall_works() {
        let mut calc = Calculator::default();
        enter(&mut calc, &["2", "+", "3", "=", "C"]);
        assert_eq!(calc.display, "0");
        assert_eq!(calc.history.len(), 1);
        let value = calc.history[0].result.clone();
        calc.recall(&value);
        enter(&mut calc, &["*", "2", "="]);
        assert_eq!(calc.display, "10");
        calc.clear_history();
        assert!(calc.history.is_empty());
    }
}
