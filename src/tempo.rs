//! Couleur des jours EDF Tempo (bleu, blanc, rouge) pour l'encart du plan.
//!
//! Source : api-couleur-tempo.fr (données publiques RTE, sans compte). Rien
//! de l'élevage n'est envoyé : on demande la couleur d'aujourd'hui et de
//! demain, et le compte des jours de la saison (gardé en mémoire seulement).
//! Les couleurs lues sont gardées en base (table tempo_jour) ;
//! celle de demain est publiée vers 11 h, on la redemande au plus tous les
//! quarts d'heure tant qu'elle manque. Un jour Tempo va de 6 h à 6 h.

use chrono::{Duration, Local, NaiveDate, Timelike};
use serde_json::{json, Value};
use sqlx::SqlitePool;
use std::sync::Mutex;
use std::time::Instant;

pub const TABLE_SQL: &str = "CREATE TABLE IF NOT EXISTS tempo_jour (date TEXT PRIMARY KEY, couleur TEXT NOT NULL)";

/// Dernière demande faite à la source : pas plus d'une tous les quarts d'heure.
static DERNIER_ESSAI: Mutex<Option<Instant>> = Mutex::new(None);
const ATTENTE_S: u64 = 15 * 60;

/// Code de la source (1 bleu, 2 blanc, 3 rouge ; 0 = pas encore connu).
pub fn couleur_du_code(code: i64) -> Option<&'static str> {
    match code {
        1 => Some("bleu"),
        2 => Some("blanc"),
        3 => Some("rouge"),
        _ => None,
    }
}

async fn lue(pool: &SqlitePool, date: NaiveDate) -> Option<String> {
    sqlx::query_scalar("SELECT couleur FROM tempo_jour WHERE date=?")
        .bind(date.format("%Y-%m-%d").to_string())
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
}

/// Compte des jours de la saison et heure de la dernière demande.
static BILAN: Mutex<(Option<Instant>, Value)> = Mutex::new((None, Value::Null));

/// Jours passés et restants par couleur, depuis le 1er septembre.
fn lire_bilan(r: &Value) -> Option<Value> {
    let n = |cle: &str| r.get(cle).and_then(Value::as_i64);
    let ligne = |couleur: &str, pluriel: &str| {
        Some(json!({
            "couleur": couleur,
            "passes": n(&format!("jours{pluriel}Consommes"))?,
            "restants": n(&format!("jours{pluriel}Restants"))?,
        }))
    };
    let jusqu = r.get("dernierJourInclus").and_then(Value::as_str)?;
    let jusqu = NaiveDate::parse_from_str(jusqu, "%Y-%m-%d").ok()?;
    Some(json!({
        "jusqu": jusqu.format("%d/%m").to_string(),
        "couleurs": [ligne("rouge", "Rouges")?, ligne("blanc", "Blancs")?, ligne("bleu", "Bleus")?],
    }))
}

/// Dernier compte connu ; redemandé au plus tous les quarts d'heure.
async fn bilan() -> Value {
    let essayer = {
        let mut b = BILAN.lock().unwrap_or_else(|e| e.into_inner());
        let oui = b.0.is_none_or(|t| t.elapsed().as_secs() >= ATTENTE_S);
        if oui {
            b.0 = Some(Instant::now());
        }
        oui
    };
    if essayer {
        match interroger("stats").await {
            Ok(r) => {
                if let Some(v) = lire_bilan(&r) {
                    BILAN.lock().unwrap_or_else(|e| e.into_inner()).1 = v;
                }
            }
            Err(e) => tracing::debug!(erreur=%e, "compte des jours Tempo non lu"),
        }
    }
    BILAN.lock().unwrap_or_else(|e| e.into_inner()).1.clone()
}

async fn interroger(chemin: &str) -> Result<Value, String> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(8))
        .user_agent("EO_Sevel")
        .build()
        .map_err(|e| e.to_string())?;
    client
        .get(format!("https://www.api-couleur-tempo.fr/api/{chemin}"))
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
}

async fn demander(pool: &SqlitePool, quel: &str) -> Result<(), String> {
    let reponse = interroger(&format!("jourTempo/{quel}")).await?;
    let date = reponse.get("dateJour").and_then(Value::as_str).and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok());
    let couleur = reponse.get("codeJour").and_then(Value::as_i64).and_then(couleur_du_code);
    if let (Some(date), Some(couleur)) = (date, couleur) {
        sqlx::query("INSERT OR REPLACE INTO tempo_jour(date, couleur) VALUES (?,?)")
            .bind(date.format("%Y-%m-%d").to_string())
            .bind(couleur)
            .execute(pool)
            .await
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Jour Tempo en cours à cette heure (avant 6 h : celui de la veille).
pub fn jour_tempo(maintenant: chrono::NaiveDateTime) -> NaiveDate {
    if maintenant.hour() < 6 {
        maintenant.date() - Duration::days(1)
    } else {
        maintenant.date()
    }
}

/// Couleurs pour l'encart : le jour Tempo en cours et le suivant.
pub async fn encart(pool: &SqlitePool) -> Value {
    let maintenant = Local::now().naive_local();
    let jour = jour_tempo(maintenant);
    let suivant = jour + Duration::days(1);
    let (mut actuelle, mut prochaine) = (lue(pool, jour).await, lue(pool, suivant).await);
    if actuelle.is_none() || prochaine.is_none() {
        let essayer = {
            let mut dernier = DERNIER_ESSAI.lock().unwrap_or_else(|e| e.into_inner());
            let oui = dernier.is_none_or(|t| t.elapsed().as_secs() >= ATTENTE_S);
            if oui {
                *dernier = Some(Instant::now());
            }
            oui
        };
        if essayer {
            // La source ne parle que d'aujourd'hui et de demain (dates du calendrier).
            for quel in ["today", "tomorrow"] {
                if let Err(e) = demander(pool, quel).await {
                    tracing::debug!(erreur=%e, "couleur Tempo non lue");
                }
            }
            actuelle = lue(pool, jour).await;
            prochaine = lue(pool, suivant).await;
        }
    }
    json!({
        "bilan": bilan().await,
        "actuelle": actuelle,
        "prochaine": prochaine,
        "actuelle_jusqua": if maintenant.hour() < 6 { "jusqu’à 6 h" } else { "jusqu’à demain 6 h" },
        "prochaine_texte": if maintenant.hour() < 6 { "après 6 h" } else { "demain" },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn le_compte_des_jours_se_lit() {
        let r = json!({"dernierJourInclus": "2026-12-28",
            "joursBleusConsommes": 95, "joursBlancsConsommes": 19, "joursRougesConsommes": 5,
            "joursBleusRestants": 205, "joursBlancsRestants": 24, "joursRougesRestants": 17});
        let b = lire_bilan(&r).unwrap();
        assert_eq!(b["jusqu"], "28/12");
        assert_eq!(b["couleurs"][0], json!({"couleur": "rouge", "passes": 5, "restants": 17}));
        assert_eq!(b["couleurs"][2], json!({"couleur": "bleu", "passes": 95, "restants": 205}));
        assert_eq!(lire_bilan(&json!({"message": "indisponible"})), None);
    }

    #[test]
    fn le_jour_tempo_commence_a_6_h() {
        let t = |h: u32| NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_opt(h, 30, 0).unwrap();
        assert_eq!(jour_tempo(t(5)), NaiveDate::from_ymd_opt(2026, 12, 2).unwrap());
        assert_eq!(jour_tempo(t(6)), NaiveDate::from_ymd_opt(2026, 12, 3).unwrap());
        assert_eq!(couleur_du_code(3), Some("rouge"));
        assert_eq!(couleur_du_code(0), None);
    }
}
