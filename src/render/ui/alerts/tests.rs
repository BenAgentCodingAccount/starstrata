use super::*;

fn card(kind: AlertKind, cases: usize) -> AlertCard {
    AlertCard {
        kind,
        name: format!("{kind:?}"),
        advice: "See to it.".to_string(),
        deadly: true,
        flash: false,
        cases: vec![("Station".to_string(), "2 min".to_string()); cases],
    }
}

#[test]
fn a_card_looks_there_its_cross_dismisses_it_and_the_button_opens_the_window() {
    let view = CardsView {
        cards: AlertKind::ALL[..7].iter().map(|&k| card(k, 3)).collect(),
        dismissed: 2,
    };
    let sheet = alert_cards(&view, 1268, (1280, 720), None);
    let of = |hit| sheet.spots.iter().find(|s| s.1 == hit).map(|s| s.0);
    let first = AlertKind::ALL[0];
    let look = of(CardHit::Look(first)).unwrap();
    assert_eq!(
        sheet.at((look.x + 5, look.centre().1)),
        Some(CardHit::Look(first))
    );
    let cross = of(CardHit::Dismiss(first)).unwrap();
    assert_eq!(sheet.at(cross.centre()), Some(CardHit::Dismiss(first)));
    assert!(of(CardHit::Look(AlertKind::ALL[MOST_CARDS])).is_none());
    assert!(sheet.ui.iter().any(|e| e.text() == Some("Alerts  +4")));
    assert!(of(CardHit::Window).unwrap().bottom() < 720);
    let tip = alert_cards(&view, 1268, (1280, 720), Some((look.x + 5, look.y + 5)));
    assert!(tip.ui.iter().any(|e| e.text() == Some("See to it.")));
}
