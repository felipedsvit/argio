//! Alterações que trocam valores e mantêm o JSON válido.
//!
//! A `libFuzzer` altera bytes, e quase todo resultado para no leitor de JSON. Estas alterações chegam
//! às regras que vêm depois dele.

use serde_json::{Value, json};

/// Define um alvo que recebe bytes, com as alterações deste módulo.
///
/// O corpo diz se vale a pena continuar a partir da entrada. Guardar só o que o leitor aceita mantém o
/// esforço fora do JSON quebrado, que fica a uma alteração de distância.
#[macro_export]
macro_rules! target {
    (|$bytes:ident| $body:block) => {
        libfuzzer_sys::fuzz_target!(|$bytes: &[u8]| -> libfuzzer_sys::Corpus { $body });
        libfuzzer_sys::fuzz_mutator!(|data: &mut [u8], size: usize, max_size: usize, seed: u32| {
            $crate::mutate(data, size, max_size, seed)
        });
    };
}

/// Altera `data[..size]` e devolve o novo tamanho. A mesma `seed` faz sempre a mesma alteração.
pub fn mutate(data: &mut [u8], size: usize, max_size: usize, seed: u32) -> usize {
    let mut draw = Draw(seed.into());
    // Parte das alterações continua a ser em bytes, para também chegar a JSON inválido.
    if draw.below(4) > 0
        && let Ok(mut root) = serde_json::from_slice::<Value>(&data[..size])
    {
        for _ in 0..=draw.below(3) {
            change(&mut root, &mut draw);
        }
        let bytes = root.to_string().into_bytes();
        if bytes.len() <= max_size {
            data[..bytes.len()].copy_from_slice(&bytes);
            return bytes.len();
        }
    }
    libfuzzer_sys::fuzzer_mutate(data, size, max_size)
}

fn change(root: &mut Value, draw: &mut Draw) {
    let other = pick(root, draw).clone();
    match pick(root, draw) {
        Value::Array(items) if draw.below(4) > 0 => {
            let at = draw.below(items.len() + 1);
            if at < items.len() && draw.below(2) == 0 {
                items.remove(at);
            } else {
                let from = draw.below(items.len().max(1));
                let item = items.get(from).cloned().unwrap_or(other);
                // Várias de uma vez, porque crescer aos poucos não alcança código novo no caminho.
                items.splice(at..at, vec![item; 1 << draw.below(6)]);
            }
        }
        Value::Object(fields) if draw.below(4) > 0 => {
            let key = fields.keys().nth(draw.below(fields.len().max(1))).cloned();
            fields.remove(&key.unwrap_or_default());
        }
        node if draw.below(2) == 0 => *node = other,
        node => *node = edge(draw),
    }
}

/// Desce ao acaso a partir de `node`. Assim, um campo do início pesa mais do que um item de uma
/// lista longa.
fn pick<'a>(node: &'a mut Value, draw: &mut Draw) -> &'a mut Value {
    let inside = match node {
        Value::Array(items) => items.len(),
        Value::Object(fields) => fields.len(),
        _ => 0,
    };
    if inside == 0 || draw.below(8) == 0 {
        return node;
    }
    let at = draw.below(inside);
    match node {
        Value::Array(items) => pick(&mut items[at], draw),
        Value::Object(fields) => pick(fields.values_mut().nth(at).expect("below the length"), draw),
        leaf => leaf,
    }
}

/// Valores nos limites do formato, ou logo depois deles.
fn edge(draw: &mut Draw) -> Value {
    let values = [
        json!(0),
        json!(1),
        json!(-1),
        json!(2),
        json!(90),
        json!(180),
        json!(270),
        json!(360),
        json!(1_000_000),
        json!(1_000_001),
        json!(i32::MIN),
        json!(u32::MAX),
        json!(i64::MAX),
        json!(u64::MAX),
        json!(0.5),
        json!(null),
        json!(true),
        json!([]),
        json!({}),
        json!(""),
        json!("a"),
        json!("\0"),
        json!("\u{202e}ção"),
        json!("a".repeat(300)),
    ];
    values[draw.below(values.len())].clone()
}

/// Números ao acaso, sempre os mesmos para a mesma semente (SplitMix64).
struct Draw(u64);

impl Draw {
    fn below(&mut self, limit: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut mixed = self.0;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        ((mixed ^ (mixed >> 31)) % limit as u64) as usize
    }
}
