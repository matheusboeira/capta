mod punycode;

use std::net::{Ipv4Addr, Ipv6Addr};

use self::punycode::unfolded;

const SCHEMES: [&str; 2] = ["https://", "http://"];
const NEVER_IN_A_LINK: [char; 4] = ['"', '<', '>', '\\'];
const HIDDEN: [(char, char); 4] =
    [('\u{200B}', '\u{200F}'), ('\u{202A}', '\u{202E}'), ('\u{2060}', '\u{2069}'), ('\u{FEFF}', '\u{FEFF}')];
const END_OF_THE_HOST: [char; 3] = ['/', '?', '#'];
const END_OF_THE_PATH: [char; 2] = ['?', '#'];
const IN_A_NAME: [char; 2] = ['-', '_'];
const LATIN_WITH_ACCENTS: [(char, char); 2] = [('\u{C0}', '\u{24F}'), ('\u{1E00}', '\u{1EFF}')];
const USUAL_ENDINGS: [&str; 5] = ["com", "net", "org", "gov", "edu"];
const OTHER_ENDINGS: [&str; 12] =
    ["br", "pt", "io", "app", "dev", "co", "info", "biz", "shop", "store", "online", "site"];
const BEFORE_A_COUNTRY: [&str; 9] = ["com", "net", "org", "gov", "edu", "co", "ac", "jus", "leg"];
const COUNTRY_LETTERS: usize = 2;
const WWW: &str = "www.";
const HEXADECIMAL: &str = "0x";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Doubt {
    OtherSite { opens: String, shows: String },
    MixedLetters,
    OnlyANumber,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    pub address: String,
    pub host: String,
    pub rest: String,
    pub doubt: Option<Doubt>,
}

impl Link {
    pub fn read(text: &str) -> Option<Link> {
        let address = text.trim();
        let scheme = SCHEMES.into_iter().find(|scheme| starts_with(address, scheme))?;

        if address.contains(|letter: char| letter.is_whitespace() || is_hidden(letter))
            || address.contains(NEVER_IN_A_LINK)
        {
            return None;
        }

        let after = &address[scheme.len()..];
        let (authority, tail) = after.split_at(after.find(END_OF_THE_HOST).unwrap_or(after.len()));
        let (user, place) = authority.rsplit_once('@').unwrap_or(("", authority));
        let (host, port) = place.split_at(end_of_the_name(place));
        let host = host.to_lowercase();
        let is_a_host = is_numbered(&host) || is_a_name(&host);

        (is_a_host && is_a_port(port)).then(|| Link {
            address: address.into(),
            doubt: doubt_about(user, &host, tail),
            host,
            rest: format!("{port}{}", if tail == "/" { "" } else { tail }),
        })
    }
}

pub fn is_hidden(letter: char) -> bool {
    letter.is_control() || is_within(letter, &HIDDEN)
}

fn is_within(letter: char, ranges: &[(char, char)]) -> bool {
    ranges.iter().any(|(first, last)| (*first..=*last).contains(&letter))
}

fn starts_with(text: &str, start: &str) -> bool {
    text.get(..start.len()).is_some_and(|begins| begins.eq_ignore_ascii_case(start))
}

fn end_of_the_name(place: &str) -> usize {
    let bracket = place.find(']').map_or(0, |bracket| bracket + 1);

    place[bracket..].find(':').map_or(place.len(), |colon| bracket + colon)
}

fn is_a_port(port: &str) -> bool {
    port.is_empty() || port.strip_prefix(':').is_some_and(|digits| digits.bytes().all(|digit| digit.is_ascii_digit()))
}

fn is_a_name(host: &str) -> bool {
    let is_a_label = |label: &str| {
        !label.is_empty() && label.chars().all(|letter| letter.is_alphanumeric() || IN_A_NAME.contains(&letter))
    };

    host.strip_suffix('.').unwrap_or(host).split('.').all(is_a_label)
}

fn is_numbered(host: &str) -> bool {
    let last = host.strip_suffix('.').unwrap_or(host).rsplit('.').next().unwrap_or_default();
    let is_a_number = !last.is_empty() && last.bytes().all(|digit| digit.is_ascii_digit());

    is_in_brackets(host).is_some() || is_a_number || (last.starts_with(HEXADECIMAL) && is_a_name(host))
}

fn is_in_brackets(host: &str) -> Option<Ipv6Addr> {
    host.strip_prefix('[')?.strip_suffix(']')?.parse().ok()
}

fn is_in_this_network(host: &str) -> bool {
    let is_near = |address: Ipv4Addr| address.is_private() || address.is_loopback() || address.is_link_local();
    let is_a_near_six =
        |address: Ipv6Addr| address.is_loopback() || address.is_unique_local() || address.is_unicast_link_local();

    host.parse().is_ok_and(is_near) || is_in_brackets(host).is_some_and(is_a_near_six)
}

fn doubt_about(user: &str, host: &str, tail: &str) -> Option<Doubt> {
    if let Some(shows) = other_site(user, host, tail) {
        return Some(Doubt::OtherSite { opens: site_of(host), shows });
    }

    if mixes_letters(host) {
        return Some(Doubt::MixedLetters);
    }

    (is_numbered(host) && !is_in_this_network(host)).then_some(Doubt::OnlyANumber)
}

fn other_site(user: &str, host: &str, tail: &str) -> Option<String> {
    let user = user.split(':').next().filter(|user| !user.is_empty());
    let path = &tail[..tail.find(END_OF_THE_PATH).unwrap_or(tail.len())];
    let in_the_path = || path.split('/').find_map(|part| site_named_in(&part.to_lowercase()));
    let named = user.map(str::to_owned).or_else(|| site_named_before(host)).or_else(in_the_path)?;

    (site_of(&named) != site_of(host)).then_some(named)
}

fn site_of(host: &str) -> String {
    let labels: Vec<&str> = host.split('.').filter(|label| !label.is_empty()).collect();

    if is_numbered(host) {
        return host.into();
    }

    labels[labels.len() - labels_of_the_site(&labels)..].join(".")
}

fn labels_of_the_site(labels: &[&str]) -> usize {
    let has_a_country = matches!(labels, [.., before, country]
        if BEFORE_A_COUNTRY.contains(before) && country.len() == COUNTRY_LETTERS);

    labels.len().min(2 + usize::from(has_a_country))
}

fn site_named_before(host: &str) -> Option<String> {
    let labels: Vec<&str> = host.split('.').filter(|label| !label.is_empty()).collect();
    let before = labels.len() - labels_of_the_site(&labels);

    (1..before).find_map(|place| site_ending_at(&labels, place, &USUAL_ENDINGS))
}

fn site_named_in(part: &str) -> Option<String> {
    let labels: Vec<&str> = part.split('.').collect();

    if labels.iter().any(|label| !is_a_name(label)) {
        return None;
    }

    let last = labels.len() - 1;
    let usual = (1..labels.len()).find_map(|place| site_ending_at(&labels, place, &USUAL_ENDINGS));

    usual.or_else(|| site_ending_at(&labels, last.max(1), &OTHER_ENDINGS))
}

fn site_ending_at(labels: &[&str], place: usize, endings: &[&str]) -> Option<String> {
    let ending = start_of(labels.get(place)?);
    let country = labels.get(place + 1).map(|label| start_of(label)).filter(|country| {
        country.len() == COUNTRY_LETTERS && BEFORE_A_COUNTRY.contains(&ending) && labels[place] == ending
    });

    if !endings.contains(&ending) {
        return None;
    }

    let name = labels[..place].iter().copied().chain([ending]).chain(country).collect::<Vec<_>>().join(".");
    let name = name.strip_prefix(WWW).unwrap_or(&name);

    name.contains('.').then(|| name.into())
}

fn start_of(label: &str) -> &str {
    label.split('-').next().unwrap_or(label)
}

fn mixes_letters(host: &str) -> bool {
    let whole: String = host.split('.').map(unfolded).collect();
    let is_latin = |letter: char| letter.is_ascii() || is_within(letter, &LATIN_WITH_ACCENTS);
    let letters = || whole.chars().filter(|letter| letter.is_alphabetic());

    letters().any(is_latin) && !letters().all(is_latin)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn doubt(address: &str) -> Option<Doubt> {
        Link::read(address).unwrap_or_else(|| panic!("{address} is a link")).doubt
    }

    fn other(opens: &str, shows: &str) -> Option<Doubt> {
        Some(Doubt::OtherSite { opens: opens.into(), shows: shows.into() })
    }

    #[test]
    fn a_link_shows_the_site_apart_from_the_rest() {
        let parts = |address: &str| Link::read(address).map(|link| (link.host, link.rest)).unwrap();
        let pair = |host: &str, rest: &str| (host.to_owned(), rest.to_owned());

        assert_eq!(parts("https://exemplo.com/cardapio"), pair("exemplo.com", "/cardapio"));
        assert_eq!(parts(" HTTPS://WWW.Exemplo.COM.BR/ "), pair("www.exemplo.com.br", ""));
        assert_eq!(parts("http://exemplo.com:8080?mesa=1"), pair("exemplo.com", ":8080?mesa=1"));
        assert_eq!(parts("https://ana:1234@exemplo.com/a@b"), pair("exemplo.com", "/a@b"));
    }

    #[test]
    fn what_is_not_a_clean_web_address_is_not_a_link() {
        for text in [
            "exemplo.com",
            "Mesa 12",
            "https://",
            "https:///exemplo.com",
            "https://exemplo.com/a b",
            "https://exemplo.com/\"--flag",
            "https://exemplo.com\\@outro.com",
            "https://exemplo.com/\u{202E}gnp.exe",
            "https://exem%70lo.com",
            "https://exemplo..com",
            "https://exemplo.com:porta/",
            "javascript:alert(1)",
            "file:///C:/Windows/notepad.exe",
            "ms-settings:display",
        ] {
            assert_eq!(Link::read(text), None, "{text}");
        }
    }

    #[test]
    fn usual_links_raise_no_doubt() {
        for address in [
            "https://exemplo.com/cardapio",
            "https://www.exemplo.com.br/loja/index.html",
            "https://exemplo.com/fotos/praia.png",
            "https://exemplo.com/baixar/arquivo.zip",
            "https://exemplo.com/v1.2.3/notas.md",
            "https://exemplo.com/abrir?url=https://outro.com/pagina",
            "https://exemplo.com/#outro.com",
            "https://loja.exemplo.com/www.exemplo.com/ofertas",
            "https://meu.app.exemplo.com/",
            "https://api.dev.exemplo.io/",
            "https://loja.br.exemplo.com/",
            "https://sso.acesso.gov.br/login",
            "https://padaria-são-joão.com.br/pão",
            "https://xn--po-sia.com.br/",
            "https://пример.рф/",
            "https://exemplo.com/@ana.silva",
            "http://intranet/ponto",
            "http://localhost:3000/teste",
            "http://192.168.0.1/",
            "http://10.0.0.7:8080/tv",
            "http://[fe80::1]/",
        ] {
            assert_eq!(doubt(address), None, "{address}");
        }
    }

    #[test]
    fn a_link_that_shows_the_name_of_another_site_says_where_it_goes() {
        for (address, opens, shows) in [
            ("https://exemplo.net/banco-teste.com/entrar?id=8412", "exemplo.net", "banco-teste.com"),
            ("https://exemplo.net/www.banco-teste.com.br", "exemplo.net", "banco-teste.com.br"),
            ("https://exemplo.net/BANCO-TESTE.COM", "exemplo.net", "banco-teste.com"),
            ("https://exemplo.net/banco-teste.com.br-seguro/", "exemplo.net", "banco-teste.com.br"),
            ("https://exemplo.net/banco-teste.app", "exemplo.net", "banco-teste.app"),
            ("https://banco-teste.com.exemplo.net/", "exemplo.net", "banco-teste.com"),
            ("https://www.banco-teste.com.br.exemplo.net/", "exemplo.net", "banco-teste.com.br"),
            ("https://banco-teste.com.br-entrar.net/", "br-entrar.net", "banco-teste.com.br"),
            ("https://banco-teste.com@exemplo.net/", "exemplo.net", "banco-teste.com"),
            ("https://banco-teste.com:443@exemplo.com.br/", "exemplo.com.br", "banco-teste.com"),
            ("https://banco@203.0.113.7/", "203.0.113.7", "banco"),
        ] {
            assert_eq!(doubt(address), other(opens, shows), "{address}");
        }
    }

    #[test]
    fn a_name_with_letters_of_another_alphabet_raises_a_doubt_also_when_folded() {
        for address in
            ["https://ex\u{435}mplo.com/entrar", "https://\u{430}\u{440}\u{440}.com", "https://xn--exmplo-4of.com/"]
        {
            assert_eq!(doubt(address), Some(Doubt::MixedLetters), "{address}");
        }
    }

    #[test]
    fn a_number_in_place_of_a_name_raises_a_doubt_outside_this_network() {
        for address in [
            "http://203.0.113.7/entrar",
            "http://3405803783/",
            "http://0xCB007107/",
            "http://010.0.0.1/",
            "http://[2001:db8::1]:8080/",
        ] {
            assert_eq!(doubt(address), Some(Doubt::OnlyANumber), "{address}");
        }
    }
}
