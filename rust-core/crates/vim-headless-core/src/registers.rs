use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

use crate::Engine;

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize, Default)]
pub(crate) struct RegisterValue {
    pub(crate) text: String,
    pub(crate) linewise: bool,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub(crate) struct Registers {
    unnamed: RegisterValue,
    yank_zero: RegisterValue,
    delete_numbered: Vec<RegisterValue>,
    small_delete: RegisterValue,
    named: BTreeMap<char, RegisterValue>,
}

impl Default for Registers {
    fn default() -> Self {
        Self {
            unnamed: RegisterValue::default(),
            yank_zero: RegisterValue::default(),
            delete_numbered: vec![RegisterValue::default(); 9],
            small_delete: RegisterValue::default(),
            named: BTreeMap::new(),
        }
    }
}

impl Engine {
    pub(crate) fn write_yank_register(&mut self, text: String, linewise: bool) {
        self.write_registers(RegisterValue { text, linewise }, true);
    }

    pub(crate) fn write_delete_register(&mut self, text: String, linewise: bool) {
        self.write_registers(RegisterValue { text, linewise }, false);
    }

    pub(crate) fn read_register_for_paste(&mut self) -> RegisterValue {
        let selected = self.consume_selected_register();
        self.read_register(selected)
    }

    pub(crate) fn read_unnamed_register(&self) -> RegisterValue {
        self.read_register(None)
    }

    fn write_registers(&mut self, value: RegisterValue, is_yank: bool) {
        if let Some(register) = self.consume_selected_register() {
            let lower = register.to_ascii_lowercase();

            if lower != register {
                let current = self.registers.named.entry(lower).or_default();
                current.text = format!("{}{}", current.text, value.text);
                current.linewise = current.linewise || value.linewise;
                self.registers.unnamed = current.clone();
                return;
            }

            match lower {
                '_' | ':' | '.' | '%' | '#' | '=' | '/' => {}
                '"' => {
                    self.registers.unnamed = value.clone();
                    self.registers.yank_zero = value;
                }
                '-' => {
                    self.registers.unnamed = value.clone();
                    self.registers.small_delete = value;
                }
                '0' => {
                    self.registers.unnamed = value.clone();
                    self.registers.yank_zero = value;
                }
                '1'..='9' => {
                    self.registers.unnamed = value.clone();
                    let index = usize::from(lower as u8 - b'1');
                    if index < self.registers.delete_numbered.len() {
                        self.registers.delete_numbered[index] = value;
                    }
                }
                _ => {
                    self.registers.unnamed = value.clone();
                    self.registers.named.insert(lower, value);
                }
            }
            return;
        }

        self.registers.unnamed = value.clone();
        if is_yank {
            self.registers.yank_zero = value;
            return;
        }

        let contains_newline = value.text.contains('\n');
        if !contains_newline {
            self.registers.small_delete = value.clone();
        }
        if value.linewise || contains_newline {
            self.registers.delete_numbered.insert(0, value);
            if self.registers.delete_numbered.len() > 9 {
                let _ = self.registers.delete_numbered.pop();
            }
        }
    }

    fn read_register(&self, register: Option<char>) -> RegisterValue {
        let Some(register) = register else {
            return self.registers.unnamed.clone();
        };

        match register {
            '"' => self.registers.unnamed.clone(),
            '0' => self.registers.yank_zero.clone(),
            '1'..='9' => {
                let index = usize::from(register as u8 - b'1');
                self.registers
                    .delete_numbered
                    .get(index)
                    .cloned()
                    .unwrap_or_default()
            }
            '-' => self.registers.small_delete.clone(),
            '_' => RegisterValue::default(),
            other => {
                let lower = other.to_ascii_lowercase();
                self.registers
                    .named
                    .get(&lower)
                    .cloned()
                    .unwrap_or_default()
            }
        }
    }
}
