use super::links::{Link, is_hidden};

const PIX_START: &str = "000201";
const PIX_NETWORK: &str = "br.gov.bcb.pix";
const ACCOUNTS: std::ops::RangeInclusive<u8> = 26..=51;
const NETWORK: u8 = 0;
const VALUE: u8 = 54;
const PAYEE: u8 = 59;
const DIGITS_IN_A_HEAD: usize = 2;
const CENTS: usize = 2;
const THOUSAND: usize = 3;
const MARKS: [char; 2] = [',', '.'];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Payment {
    pub payee: String,
    value: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CodeContent {
    Link(Link),
    Payment(Payment),
    Text(String),
}

impl CodeContent {
    pub fn of(text: &str) -> CodeContent {
        let link = || Link::read(text).map(CodeContent::Link);

        Payment::read(text)
            .map(CodeContent::Payment)
            .or_else(link)
            .unwrap_or_else(|| CodeContent::Text(on_one_line(text)))
    }
}

impl Payment {
    fn read(text: &str) -> Option<Payment> {
        let text = text.trim();
        let fields = fields_of(text.starts_with(PIX_START).then_some(text)?)?;
        let field = |wanted: u8| fields.iter().find(|(id, _)| *id == wanted).map(|(_, value)| value.as_str());

        let is_pix = fields.iter().filter(|(id, _)| ACCOUNTS.contains(id)).any(|(_, account)| {
            let network = fields_of(account).and_then(|parts| parts.into_iter().find(|(id, _)| *id == NETWORK));

            network.is_some_and(|(_, name)| name.eq_ignore_ascii_case(PIX_NETWORK))
        });

        let payee = on_one_line(field(PAYEE)?);

        (is_pix && !payee.is_empty()).then(|| Payment {
            payee,
            value: field(VALUE).filter(|value| is_a_value(value)).map(str::to_owned),
        })
    }

    pub fn value(&self, decimal_mark: &str) -> Option<String> {
        let (whole, cents) = self.value.as_deref()?.split_once('.').unwrap_or((self.value.as_deref()?, ""));
        let thousand_mark = MARKS.into_iter().find(|mark| !decimal_mark.contains(*mark))?;
        let digits: Vec<char> = whole.chars().rev().collect();
        let groups: Vec<String> = digits.chunks(THOUSAND).map(|group| group.iter().collect()).collect();
        let whole: String = groups.join(&thousand_mark.to_string()).chars().rev().collect();

        Some(format!("R$ {whole}{decimal_mark}{cents:0<CENTS$}"))
    }
}

fn is_a_value(value: &str) -> bool {
    let (whole, cents) = value.split_once('.').unwrap_or((value, ""));
    let digits = || whole.bytes().chain(cents.bytes());

    !whole.is_empty()
        && cents.len() <= CENTS
        && digits().all(|digit| digit.is_ascii_digit())
        && digits().any(|digit| digit != b'0')
}

fn fields_of(text: &str) -> Option<Vec<(u8, String)>> {
    let letters: Vec<char> = text.chars().collect();
    let mut left = letters.as_slice();
    let mut fields = Vec::new();

    while !left.is_empty() {
        let (id, after) = number_at(left)?;
        let (length, after) = number_at(after)?;
        let (value, after) = after.split_at_checked(usize::from(length))?;
        fields.push((id, value.iter().collect()));
        left = after;
    }

    Some(fields)
}

fn number_at(letters: &[char]) -> Option<(u8, &[char])> {
    let (digits, after) = letters.split_at_checked(DIGITS_IN_A_HEAD)?;
    let number: String = digits.iter().collect();

    number.parse().ok().map(|number| (number, after))
}

fn on_one_line(text: &str) -> String {
    let shown: String = text.chars().map(|letter| if is_hidden(letter) { ' ' } else { letter }).collect();

    shown.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    const PIX: &str = "00020126580014br.gov.bcb.pix0136123e4567-e12b-12d3-a456-426655440000520400005303986540525.005802BR5913Padaria Teste6009SAO PAULO62070503***6304ABCD";

    fn payment(text: &str) -> Payment {
        match CodeContent::of(text) {
            CodeContent::Payment(payment) => payment,
            other => panic!("{other:?} is not a payment"),
        }
    }

    #[test]
    fn a_pix_says_who_receives_and_how_much() {
        let pix = payment(PIX);

        assert_eq!(pix.payee, "Padaria Teste");
        assert_eq!(pix.value(","), Some("R$ 25,00".into()));
        assert_eq!(payment(&PIX.replace("540525.00", "54091234567.5")).value(","), Some("R$ 1.234.567,50".into()));
        assert_eq!(payment(&PIX.replace("540525.00", "540425.5")).value("."), Some("R$ 25.50".into()));
        assert_eq!(payment(&PIX.replace("540525.00", "")).value(","), None);
        assert_eq!(payment(&PIX.replace("540525.00", "54040.00")).value(","), None);
        assert_eq!(payment(&PIX.replace("5913Padaria Teste", "5911Pão & Café\n")).payee, "Pão & Café");
    }

    #[test]
    fn a_payment_of_another_network_or_cut_short_is_only_text() {
        for text in [&PIX.replace("br.gov.bcb.pix", "com.outra.rede"), &PIX[..60], "000201"] {
            assert_eq!(CodeContent::of(text), CodeContent::Text((*text).into()));
        }
    }

    #[test]
    fn a_link_is_a_link_and_everything_else_is_text_on_one_line() {
        assert!(matches!(CodeContent::of("https://exemplo.com"), CodeContent::Link(_)));
        assert_eq!(
            CodeContent::of("Mesa 12,\r\nsala  dos fundos"),
            CodeContent::Text("Mesa 12, sala dos fundos".into())
        );
        assert_eq!(CodeContent::of("a\u{202E}b"), CodeContent::Text("a b".into()));
    }
}
