//! Bande conseillée pour la première insémination d'une cochette, d'après
//! sa date de naissance et le calendrier des bandes.
use super::*;
use chrono::{Days, NaiveDate};

/// Âge visé à la première IA, en jours, tant que l'éleveur n'a rien réglé.
const AGE_DEFAUT: i64 = 240;
/// On accepte d'inséminer un peu avant l'âge visé, pas davantage.
const AVANCE_MAX: i64 = 20;

#[derive(Debug, Clone, PartialEq)]
struct Creneau {
    ia: NaiveDate,
    bande: String,
    /// Faux pour une bande pas encore créée, projetée d'après l'intervalle.
    existe: bool,
}

fn date(texte: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(texte.get(..10)?, "%Y-%m-%d").ok()
}

/// Les inséminations des bandes connues, prolongées d'un intervalle à l'autre.
/// Une bande projetée reprend le groupe (« B2 ») de la bande de même rang un
/// tour plus tôt.
fn creneaux(mut bandes: Vec<(String, NaiveDate)>, gestation: i64, intervalle: i64, nombre: usize, jusque: NaiveDate) -> Vec<Creneau> {
    bandes.sort_by_key(|b| b.1);
    let mut liste: Vec<Creneau> = bandes
        .iter()
        .filter_map(|(code, mb)| Some(Creneau { ia: mb.checked_sub_days(Days::new(gestation.max(0) as u64))?, bande: code.clone(), existe: true }))
        .collect();
    if intervalle < 1 {
        return liste;
    }
    let groupes: Vec<String> = liste.iter().map(|c| c.bande.split('.').next().unwrap_or(&c.bande).to_string()).collect();
    let tour = if nombre >= 1 && groupes.len() >= nombre { groupes[groupes.len() - nombre..].to_vec() } else { Vec::new() };
    let Some(mut ia) = liste.last().map(|c| c.ia) else { return liste };
    let mut rang = 0;
    while ia < jusque {
        let Some(suivante) = ia.checked_add_days(Days::new(intervalle as u64)) else { break };
        ia = suivante;
        let bande = tour.get(rang % tour.len().max(1)).cloned().unwrap_or_default();
        liste.push(Creneau { ia, bande, existe: false });
        rang += 1;
    }
    liste
}

/// Le créneau à venir dont l'âge est le plus proche de l'âge visé.
fn choisir(naissance: NaiveDate, aujourdhui: NaiveDate, vise: i64, liste: &[Creneau]) -> Option<(&Creneau, i64)> {
    liste
        .iter()
        .filter(|c| c.ia >= aujourdhui)
        .map(|c| (c, (c.ia - naissance).num_days()))
        .filter(|(_, age)| *age >= vise - AVANCE_MAX)
        .min_by_key(|(c, age)| ((age - vise).abs(), c.ia))
}

async fn age_vise(pool: &SqlitePool) -> AppResult<i64> {
    let valeur: Option<i64> = sqlx::query_scalar("SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle='cochette_age_ia_j'")
        .fetch_optional(pool)
        .await?;
    Ok(valeur.filter(|v| (150..=400).contains(v)).unwrap_or(AGE_DEFAUT))
}

/// Ajoute `conseil` aux cochettes des listes `cles` qui ont une date de naissance.
pub(super) async fn annoter(pool: &SqlitePool, ctx: &mut Map<String, Value>, cles: &[&str]) -> AppResult<()> {
    let vise = age_vise(pool).await?;
    let gestation = load_band_schedule(pool).await?.gestation();
    let reglage = |cle: &'static str| sqlx::query_scalar::<_, i64>("SELECT CAST(valeur AS INTEGER) FROM parametre WHERE cle=?").bind(cle).fetch_optional(pool);
    let intervalle = reglage("intervalle_bandes_j").await?.unwrap_or(0);
    let nombre = reglage("nombre_bandes").await?.unwrap_or(0).max(0) as usize;
    let bandes: Vec<(String, String)> = sqlx::query_as("SELECT code,date(date_mb) FROM bande WHERE code IS NOT NULL AND date(date_mb) IS NOT NULL")
        .fetch_all(pool)
        .await?;
    let bandes = bandes.into_iter().filter_map(|(code, mb)| Some((code, date(&mb)?))).collect();
    let Some(aujourdhui) = date(&today_iso()) else { return Ok(()) };
    let liste = creneaux(bandes, gestation, intervalle, nombre, aujourdhui + Days::new(500));
    for cle in cles {
        let Some(lignes) = ctx.get_mut(*cle).and_then(Value::as_array_mut) else { continue };
        for ligne in lignes {
            let Some(naissance) = ligne.get("date_naissance").and_then(Value::as_str).and_then(date) else { continue };
            let Some((c, age)) = choisir(naissance, aujourdhui, vise, &liste) else { continue };
            ligne["conseil"] = json!({"bande": c.bande, "existe": c.existe, "ia": c.ia.format("%Y-%m-%d").to_string(), "age": age});
        }
    }
    ctx.insert("age_ia".into(), json!(vise));
    Ok(())
}

pub(super) async fn regler_age(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Form(form): Form<HashMap<String, String>>,
) -> AppResult<Response> {
    require_writer(&session)?;
    verify_csrf(&session, &form)?;
    let age = form_i64(&form, "age").filter(|v| (150..=400).contains(v)).ok_or_else(|| AppError::Invalid("Âge visé : entre 150 et 400 jours".into()))?;
    sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('cochette_age_ia_j',?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
        .bind(age.to_string())
        .execute(&state.pool)
        .await?;
    db::journal(&state.pool, &session.nom, "régler", "cochettes", &format!("âge visé à la 1re IA : {age} j"), "/cochettes").await;
    Ok(Redirect::to("/cochettes").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_bande_la_plus_proche_de_lage_vise() {
        let d = |t: &str| date(t).unwrap();
        let bandes = vec![("B1.25".to_string(), d("2026-10-14")), ("B2.33".to_string(), d("2026-12-04")), ("B3.40".to_string(), d("2027-01-20")), ("B1.47".to_string(), d("2027-03-10"))];
        let liste = creneaux(bandes, 115, 49, 3, d("2028-01-01"));
        // Née le 14/10/2026 : 228 j au 30/05/2027, plus proche de 240 que 277 j.
        let (c, age) = choisir(d("2026-10-14"), d("2026-12-23"), 240, &liste).unwrap();
        assert_eq!((c.ia, age, c.bande.as_str(), c.existe), (d("2027-05-30"), 228, "B2", false));
        // Déjà plus vieille que visé : la prochaine insémination à venir.
        let (c, _) = choisir(d("2025-12-01"), d("2026-12-23"), 240, &liste).unwrap();
        assert_eq!(c.ia, d("2027-01-03"));
    }
}
