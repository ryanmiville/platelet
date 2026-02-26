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
    named: BTreeMap<char, RegisterValue>,
}

impl Default for Registers {
    fn default() -> Self {
        Self {
            unnamed: RegisterValue::default(),
            yank_zero: RegisterValue::default(),
            delete_numbered: vec![RegisterValue::default(); 9],
            named: BTreeMap::new(),
        }
    }
}

impl Engine {
    pub(crate) fn write_yank_register(&mut self, text: String, linewise: bool) {
        let value = RegisterValue { text, linewise };
        self.registers.unnamed = value.clone();
        self.registers.yank_zero = value;

        if let Some(register) = self.consume_selected_register() {
            self.write_to_selected_register(register, self.registers.unnamed.clone());
        }
    }

    pub(crate) fn write_delete_register(&mut self, text: String, linewise: bool) {
        let contains_newline = text.contains('\n');
        let value = RegisterValue { text, linewise };

        let selected = self.consume_selected_register();
        let black_hole = selected == Some('_');
        if !black_hole {
            self.registers.unnamed = value.clone();
        }

        if let Some(register) = selected {
            self.write_to_selected_register(register, value.clone());
        }

        if linewise || contains_newline {
            self.registers.delete_numbered.insert(0, value);
            if self.registers.delete_numbered.len() > 9 {
                let _ = self.registers.delete_numbered.pop();
            }
        }
    }

    pub(crate) fn read_register_for_paste(&mut self) -> RegisterValue {
        let selected = self.consume_selected_register();
        self.read_register(selected)
    }

    pub(crate) fn read_unnamed_register(&self) -> RegisterValue {
        self.read_register(None)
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

    fn write_to_selected_register(&mut self, register: char, value: RegisterValue) {
        match register {
            '"' => {
                self.registers.unnamed = value;
            }
            '0' => {
                self.registers.yank_zero = value;
            }
            '1'..='9' => {
                let index = usize::from(register as u8 - b'1');
                if index < self.registers.delete_numbered.len() {
                    self.registers.delete_numbered[index] = value;
                }
            }
            '_' => {}
            other if other.is_ascii_uppercase() => {
                let lower = other.to_ascii_lowercase();
                let current = self.registers.named.entry(lower).or_default();
                current.text = format!("{}{}", current.text, value.text);
                current.linewise = current.linewise || value.linewise;
            }
            other => {
                let lower = other.to_ascii_lowercase();
                self.registers.named.insert(lower, value);
            }
        }
    }
}
