//! Signal d'installation anonyme.
//!
//! Une fois par jour, EO_Sevel envoie à eo-elevage.fr un numéro tiré au
//! hasard à la première mise en route, sa version et le système (linux,
//! windows). Rien d'autre : ni nom, ni animaux, ni chiffres de l'élevage.
//! Le récepteur en déduit le département à partir de l'adresse internet,
//! sans garder cette adresse. L'éleveur peut couper le signal dans
//! Paramètres (`signal_installation` = 0) ; `EO_SIGNAL=0` le coupe aussi,
//! et la démonstration ne l'envoie jamais.
//!
//! Le bilan des installations n'est lisible qu'avec la clé
//! `installations_cle`, présente dans la seule base de l'auteur.

use serde_json::{json, Value};
use sqlx::SqlitePool;

const ADRESSE_SIGNAL: &str = "https://eo-elevage.fr/eo-sevel/signal";
const ADRESSE_BILAN: &str = "https://eo-elevage.fr/eo-sevel/signal/bilan";

async fn parametre(pool: &SqlitePool, cle: &str) -> Option<String> {
    sqlx::query_scalar::<_, Option<String>>("SELECT valeur FROM parametre WHERE cle=?")
        .bind(cle)
        .fetch_optional(pool)
        .await
        .ok()
        .flatten()
        .flatten()
}

/// Le signal est actif sauf si l'éleveur l'a coupé.
pub async fn actif(pool: &SqlitePool) -> bool {
    parametre(pool, "signal_installation").await.as_deref() != Some("0")
}

/// Numéro de l'installation, tiré une fois pour toutes.
pub async fn identifiant(pool: &SqlitePool) -> Result<String, sqlx::Error> {
    sqlx::query("INSERT OR IGNORE INTO parametre(cle,valeur) VALUES('installation_id',?)")
        .bind(uuid::Uuid::new_v4().to_string())
        .execute(pool)
        .await?;
    Ok(parametre(pool, "installation_id").await.unwrap_or_default())
}

/// Contenu exact du signal : rien de plus que ces trois champs.
pub fn contenu(id: &str) -> Value {
    json!({
        "id": id,
        "version": env!("CARGO_PKG_VERSION"),
        "systeme": std::env::consts::OS,
    })
}

fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .user_agent("EO_Sevel")
        .build()
        .map_err(|e| e.to_string())
}

async fn envoyer(pool: &SqlitePool) -> Result<(), String> {
    if !actif(pool).await {
        return Ok(());
    }
    let id = identifiant(pool).await.map_err(|e| e.to_string())?;
    client()?
        .post(ADRESSE_SIGNAL)
        .json(&contenu(&id))
        .send()
        .await
        .map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn boucle(pool: SqlitePool) {
    if crate::demo_portal::enabled() || std::env::var("EO_SIGNAL").as_deref() == Ok("0") {
        return;
    }
    // Laisser le serveur démarrer avant le premier envoi.
    tokio::time::sleep(std::time::Duration::from_secs(120)).await;
    loop {
        if let Err(e) = envoyer(&pool).await {
            tracing::debug!(error=%e, "Signal d'installation non envoyé");
        }
        tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
    }
}

/// Clé de lecture du bilan (seulement dans la base de l'auteur).
pub async fn cle_bilan(pool: &SqlitePool) -> Option<String> {
    parametre(pool, "installations_cle").await.filter(|c| c.len() >= 32)
}

/// Bilan des installations, lu chez le récepteur avec la clé.
pub async fn bilan(cle: &str) -> Result<Value, String> {
    client()?
        .get(ADRESSE_BILAN)
        .header("X-Cle", cle)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .error_for_status()
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn base() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query("CREATE TABLE parametre(cle VARCHAR PRIMARY KEY, valeur VARCHAR)")
            .execute(&pool)
            .await
            .unwrap();
        pool
    }

    #[tokio::test]
    async fn identifiant_tire_une_seule_fois_et_signal_coupable() {
        let pool = base().await;
        let a = identifiant(&pool).await.unwrap();
        let b = identifiant(&pool).await.unwrap();
        assert_eq!(a, b);
        assert_eq!(a.len(), 36);
        assert!(actif(&pool).await);
        sqlx::query("INSERT INTO parametre VALUES('signal_installation','0')").execute(&pool).await.unwrap();
        assert!(!actif(&pool).await);
    }

    #[test]
    fn le_signal_ne_contient_que_trois_champs() {
        let c = contenu("abc");
        let champs: Vec<&String> = c.as_object().unwrap().keys().collect();
        assert_eq!(champs, ["id", "systeme", "version"]);
    }

    #[tokio::test]
    async fn pas_de_bilan_sans_cle() {
        let pool = base().await;
        assert!(cle_bilan(&pool).await.is_none());
    }
}
