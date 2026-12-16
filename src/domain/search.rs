const ACCENTS: [(&str, char); 7] =
    [("áàâãä", 'a'), ("éèêë", 'e'), ("íìîï", 'i'), ("óòôõö", 'o'), ("úùûü", 'u'), ("ç", 'c'), ("ñ", 'n')];

pub fn matches(text: &str, query: &str) -> bool {
    let text = folded(text);

    folded(query).split_whitespace().all(|word| text.contains(word))
}

fn folded(text: &str) -> String {
    text.to_lowercase().chars().map(without_accent).collect()
}

fn without_accent(letter: char) -> char {
    let plain = ACCENTS.iter().find(|(accented, _)| accented.contains(letter));

    plain.map_or(letter, |(_, plain)| *plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_search_ignores_case_and_accents_on_both_sides() {
        assert!(matches("Não foi possível salvar", "NAO possivel"));
        assert!(matches("Nao foi possivel", "não possível"));
        assert!(matches("AÇÃO", "acao"));
    }

    #[test]
    fn every_word_has_to_be_there_in_any_order_even_as_part_of_another() {
        assert!(matches("Pedido 4021 enviado", "enviado pedi"));
        assert!(!matches("Pedido 4021 enviado", "pedido cancelado"));
        assert!(matches("qualquer texto", "  "));
    }
}
