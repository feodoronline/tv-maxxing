//! Picks the TV a command acts on: by name or IP, or the only BRAVIA on the network.

use crate::discovery::Tv;

#[derive(Debug)]
pub enum Choice {
    One(Box<Tv>),
    /// No BRAVIA on the network (only when no name was given).
    NoneFound,
    /// More than one candidate: the user has to say which.
    Several(Vec<Tv>),
    /// A name was given and nothing matches; carries every TV found.
    NoMatch(Vec<Tv>),
}

/// `query` is matched against the name, the model and the addresses, ignoring case.
/// Without a query, only BRAVIA TVs are candidates.
pub fn choose(query: Option<&str>, tvs: Vec<Tv>) -> Choice {
    let Some(query) = query.map(str::trim).filter(|q| !q.is_empty()) else {
        let mut bravias: Vec<Tv> = tvs.into_iter().filter(|tv| tv.is_bravia).collect();
        return match bravias.len() {
            0 => Choice::NoneFound,
            1 => Choice::One(Box::new(bravias.remove(0))),
            _ => Choice::Several(bravias),
        };
    };
    let wanted = query.to_lowercase();
    let is_match = |tv: &Tv| {
        let text = |s: &Option<String>| s.as_deref().is_some_and(|s| s.to_lowercase() == wanted);
        text(&tv.name)
            || text(&tv.model)
            || tv.ip.to_string() == query
            || tv.other_ips.iter().any(|ip| ip.to_string() == query)
    };
    let mut hits: Vec<Tv> = tvs.iter().filter(|tv| is_match(tv)).cloned().collect();
    match hits.len() {
        0 => Choice::NoMatch(tvs),
        1 => Choice::One(Box::new(hits.remove(0))),
        _ => Choice::Several(hits),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::net::{IpAddr, Ipv4Addr};

    fn tv(last: u8, name: &str, bravia: bool) -> Tv {
        let mut tv = Tv::sample(IpAddr::V4(Ipv4Addr::new(192, 168, 1, last)));
        tv.name = Some(name.into());
        tv.model = bravia.then(|| "KD-65AG8".into());
        tv.is_bravia = bravia;
        tv
    }

    fn picked(c: Choice) -> String {
        match c {
            Choice::One(tv) => tv.name.unwrap(),
            other => format!("{other:?}").split('(').next().unwrap().to_string(),
        }
    }

    #[test]
    fn without_query_takes_the_only_bravia() {
        let tvs = vec![tv(30, "Salon", true), tv(40, "Chromecast", false)];
        assert_eq!(picked(choose(None, tvs.clone())), "Salon");
        assert_eq!(picked(choose(Some("  "), tvs)), "Salon");
        assert_eq!(
            picked(choose(None, vec![tv(40, "Chromecast", false)])),
            "NoneFound"
        );
        assert_eq!(
            picked(choose(None, vec![tv(30, "A", true), tv(31, "B", true)])),
            "Several"
        );
    }

    #[test]
    fn query_matches_name_model_or_ip() {
        let tvs = vec![tv(30, "Salón", true), tv(31, "Dormitorio", false)];
        assert_eq!(picked(choose(Some("SALÓN"), tvs.clone())), "Salón");
        assert_eq!(
            picked(choose(Some("192.168.1.31"), tvs.clone())),
            "Dormitorio"
        );
        assert_eq!(picked(choose(Some("kd-65ag8"), tvs.clone())), "Salón");
        assert_eq!(picked(choose(Some("Cocina"), tvs)), "NoMatch");
    }
}
