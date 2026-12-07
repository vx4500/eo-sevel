//! (2.108) Fiches de suivi de mise-bas à imprimer avant les mises-bas :
//! une seule page A4 par truie de la bande : résumé de la truie (portées
//! précédentes, moyennes comparées à l'élevage, origine, lard dorsal,
//! traitements) et cases à remplir pour l'entrée en maternité, la
//! mise-bas, les adoptions, la truie J1-J3, les soins, les pertes et le
//! sevrage.
use super::*;
use chrono::Datelike;

const TRUIES_DE_LA_BANDE: &str = "WITH ids AS (SELECT id FROM truie WHERE bande_code=(SELECT code FROM bande WHERE id=?1) \
 UNION SELECT truie_id FROM evenement WHERE bande_id=?1 AND truie_id IS NOT NULL) \
 SELECT t.id FROM ids JOIN truie t ON t.id=ids.id WHERE COALESCE(t.reformee,0)=0 ORDER BY t.num_travail COLLATE NOCASE,t.id";

type Ev = (String, String, Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<i64>, Option<String>);

fn jour(s: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok()
}

fn moyenne(valeurs: impl Iterator<Item = Option<i64>>) -> Option<f64> {
    let v: Vec<i64> = valeurs.flatten().collect();
    (!v.is_empty()).then(|| v.iter().sum::<i64>() as f64 / v.len() as f64)
}

/// « 17 », « 14,5 » : une décimale au plus, virgule française.
fn chiffre(x: f64) -> String {
    let x = (x * 10.0).round() / 10.0;
    if x.fract() == 0.0 { format!("{x:.0}") } else { format!("{x:.1}").replace('.', ",") }
}

fn arrondi(v: Option<f64>) -> Value {
    v.map(|x| json!(chiffre(x))).unwrap_or(Value::Null)
}

/// Couleur de la tuile : vert si la truie fait mieux que l'élevage.
fn couleur(truie: Option<f64>, elevage: Option<f64>, plus_est_mieux: bool) -> &'static str {
    match (truie, elevage) {
        (Some(t), Some(e)) if (t >= e) == plus_est_mieux => "vert",
        (Some(_), Some(_)) => "rouge",
        _ => "",
    }
}

#[derive(Default)]
struct Portee {
    date: String,
    nt: Option<i64>,
    nv: Option<i64>,
    mn: Option<i64>,
    ad: Option<i64>,
    re: Option<i64>,
    sevres: Option<i64>,
}

async fn fiche(pool: &SqlitePool, id: i64, today: NaiveDate, elevage: &Value) -> AppResult<Value> {
    let mut truie = rows_to_json(
        sqlx::query(
            "SELECT t.id,t.num_travail,t.num_national,t.rfid,t.race,t.date_naissance,t.pere_national,t.mere_national,t.bande_code,\
             s.nom AS salle,c.nom AS case_nom FROM truie t LEFT JOIN salle s ON s.id=t.salle_id LEFT JOIN casesalle c ON c.id=t.case_id WHERE t.id=?",
        )
        .bind(id)
        .fetch_all(pool)
        .await?,
    )?
    .remove(0);
    let evenements: Vec<Ev> = sqlx::query_as(
        "SELECT type,substr(date,1,10),nes_totaux,nes_vifs,mort_nes,momifies,nb_sevres,adoptes,retires,resultat \
         FROM evenement WHERE truie_id=? ORDER BY date,id",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let mut portees: Vec<Portee> = Vec::new();
    let mut fin_cycle: Option<NaiveDate> = None;
    for (type_, date, nt, nv, mn, _mo, sevres, ad, re, _) in &evenements {
        match type_.as_str() {
            "mise_bas" => {
                portees.push(Portee { date: date.clone(), nt: *nt, nv: *nv, mn: *mn, ad: *ad, re: *re, sevres: None });
                fin_cycle = jour(date).max(fin_cycle);
            }
            "sevrage" => {
                if let Some(p) = portees.last_mut().filter(|p| p.sevres.is_none()) {
                    p.sevres = *sevres;
                }
                fin_cycle = jour(date).max(fin_cycle);
            }
            _ => {}
        }
    }
    // Cycle en cours : IA après la dernière mise-bas ou le dernier sevrage ;
    // une série d'IA (plusieurs jours de suite) compte depuis sa première.
    let ia: Vec<NaiveDate> = evenements
        .iter()
        .filter(|e| e.0 == "ia")
        .filter_map(|e| jour(&e.1))
        .filter(|d| fin_cycle.is_none_or(|f| *d > f))
        .collect();
    let mut situation = json!({"etat":"Sans IA en cours","detail":"","dates":[]});
    if let Some(derniere) = ia.iter().max().copied() {
        let premiere = ia.iter().filter(|d| (derniere - **d).num_days() <= 5).min().copied().unwrap_or(derniere);
        let echo = evenements
            .iter()
            .filter(|e| matches!(e.0.as_str(), "echo" | "echographie"))
            .filter(|e| jour(&e.1).is_some_and(|d| d >= premiere))
            .last()
            .map(|e| format!(" · écho {} le {}", e.9.clone().unwrap_or_default(), jour(&e.1).map(|d| d.format("%d/%m").to_string()).unwrap_or_default()))
            .unwrap_or_default();
        situation = json!({
            "etat": "Gestante",
            "detail": format!("IA le {} (J{}){echo}", premiere.format("%d/%m/%Y"), (today - premiere).num_days()),
            "dates": [
                {"nom":"Entrée maternité","date":(premiere + chrono::Duration::days(110)).to_string()},
                {"nom":"Mise-bas prévue","date":(premiere + chrono::Duration::days(115)).to_string()},
            ],
        });
    } else if let Some(p) = portees.last().filter(|p| p.sevres.is_none()) {
        situation = json!({"etat":"En maternité","detail":format!("Mise-bas le {}", jour(&p.date).map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_default()),"dates":[]});
    }
    let nt = moyenne(portees.iter().map(|p| p.nt));
    let nv = moyenne(portees.iter().map(|p| p.nv));
    let mn = moyenne(portees.iter().map(|p| p.mn));
    let sev = moyenne(portees.iter().map(|p| p.sevres));
    let e = |k: &str| elevage.get(k).and_then(Value::as_f64);
    let haut = portees
        .iter()
        .filter_map(|p| p.nt.or(p.nv))
        .map(|v| v as f64)
        .chain(e("nt"))
        .fold(0.0_f64, f64::max)
        + 3.0;
    let pct = |v: Option<i64>| v.map(|v| json!(((v as f64 / haut) * 100.0).round())).unwrap_or(Value::Null);
    let barres: Vec<Value> = portees
        .iter()
        .enumerate()
        .map(|(i, p)| {
            json!({"rang":i+1,"date":p.date,"nt":p.nt,"nv":p.nv,"sevres":p.sevres,"h_nt":pct(p.nt),"h_nv":pct(p.nv),"h_sevres":pct(p.sevres)})
        })
        .collect();
    let derniere = portees.last().map(|p| json!({"date":p.date,"nt":p.nt,"nv":p.nv,"sevres":p.sevres,"ad":p.ad,"re":p.re}));
    let mut eld: Vec<(String, f64)> = sqlx::query_as(
        "SELECT substr(date,1,10),eld FROM mesuretruie WHERE truie_id=? AND eld IS NOT NULL ORDER BY date DESC,id DESC LIMIT 4",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    eld.reverse();
    let traitements: Vec<(String, Option<String>)> = sqlx::query_as(
        "SELECT substr(date,1,10),produit FROM evenement WHERE truie_id=? AND type='traitement' ORDER BY date DESC,id DESC LIMIT 3",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;
    let age = truie
        .get("date_naissance")
        .and_then(Value::as_str)
        .and_then(jour)
        .map(|n| {
            let mois = (today.year() - n.year()) * 12 + today.month() as i32 - n.month() as i32 - i32::from(today.day() < n.day());
            if mois >= 12 { format!("{} an{} {} mois", mois / 12, if mois >= 24 { "s" } else { "" }, mois % 12) } else { format!("{mois} mois") }
        });
    let map = truie.as_object_mut().expect("ligne");
    map.insert("age".into(), json!(age));
    map.insert("portee_a_venir".into(), json!(portees.len() + 1));
    map.insert("situation".into(), situation);
    map.insert(
        "tuiles".into(),
        json!([
            {"nom":"Nés totaux / portée","truie":arrondi(nt),"elevage":arrondi(e("nt")),"couleur":couleur(nt,e("nt"),true)},
            {"nom":"Nés vivants / portée","truie":arrondi(nv),"elevage":arrondi(e("nv")),"couleur":couleur(nv,e("nv"),true)},
            {"nom":"Mort-nés / portée","truie":arrondi(mn),"elevage":arrondi(e("mn")),"couleur":couleur(mn,e("mn"),false)},
            {"nom":"Sevrés / portée","truie":arrondi(sev),"elevage":arrondi(e("sevres")),"couleur":couleur(sev,e("sevres"),true)},
        ]),
    );
    map.insert("barres".into(), json!(barres));
    map.insert("h_moyenne".into(), json!(e("nv").map(|v| ((v / haut) * 100.0).round())));
    map.insert("derniere".into(), json!(derniere));
    map.insert("eld".into(), json!(eld.iter().map(|(d, v)| json!({"date":d,"eld":chiffre(*v)})).collect::<Vec<_>>()));
    map.insert("traitements".into(), json!(traitements.iter().map(|(d, p)| json!({"date":d,"produit":p})).collect::<Vec<_>>()));
    Ok(truie)
}

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
    Path(id): Path<i64>,
) -> AppResult<Html<String>> {
    if session.role == "engraisseur" {
        return Err(AppError::Forbidden);
    }
    let bande = sqlx::query("SELECT id,code,date_mb,site FROM bande WHERE id=?")
        .bind(id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or(AppError::NotFound)?;
    let bande = rows_to_json(vec![bande])?.remove(0);
    let (nt, nv, mn): (Option<f64>, Option<f64>, Option<f64>) = sqlx::query_as(
        "SELECT AVG(nes_totaux),AVG(nes_vifs),AVG(mort_nes) FROM evenement WHERE type='mise_bas'",
    )
    .fetch_one(&state.pool)
    .await?;
    let sevres: Option<f64> = sqlx::query_scalar("SELECT AVG(nb_sevres) FROM evenement WHERE type='sevrage' AND nb_sevres>0")
        .fetch_one(&state.pool)
        .await?;
    let elevage = json!({"nt":nt,"nv":nv,"mn":mn,"sevres":sevres});
    let today = chrono::Local::now().date_naive();
    let ids: Vec<i64> = sqlx::query_scalar(TRUIES_DE_LA_BANDE).bind(id).fetch_all(&state.pool).await?;
    let mut fiches = Vec::with_capacity(ids.len());
    for truie in ids {
        fiches.push(fiche(&state.pool, truie, today, &elevage).await?);
    }
    let mut ctx = context(&session);
    ctx.insert("bande".into(), bande);
    ctx.insert("fiches".into(), json!(fiches));
    ctx.insert("elevage".into(), json!({"nv":arrondi(nv)}));
    ctx.insert("today".into(), json!(today.to_string()));
    render(&state, "fiches_suivi_mise_bas.html", Value::Object(ctx))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::documents::tests::{session, state};

    #[tokio::test]
    async fn une_fiche_a4_par_truie_de_la_bande() -> anyhow::Result<()> {
        let s = state().await;
        sqlx::raw_sql(
            "INSERT INTO bande(id,code) VALUES(1,'B3'),(2,'AUTRE');
             INSERT INTO truie(id,num_travail,bande_code,date_naissance,pere_national) VALUES(1,'T-001','B3','2024-12-12','FRPERE1'),(2,'T-002','B3',NULL,NULL),(3,'T-AUTRE','AUTRE',NULL,NULL);
             INSERT INTO evenement(type,date,truie_id,nes_totaux,nes_vifs,mort_nes) VALUES('mise_bas','2026-01-10',1,18,16,2);
             INSERT INTO evenement(type,date,truie_id,nb_sevres) VALUES('sevrage','2026-02-07',1,14);
             INSERT INTO evenement(type,date,truie_id) VALUES('ia','2026-02-12',1),('ia','2026-02-13',1);
             INSERT INTO evenement(type,date,truie_id,resultat) VALUES('echographie','2026-03-12',1,'pleine');
             INSERT INTO evenement(type,date,truie_id,produit) VALUES('traitement','2026-01-20',1,'VACCIN-X');
             INSERT INTO mesuretruie(truie_id,date,eld) VALUES(1,'2026-01-05',21);",
        )
        .execute(&s.pool)
        .await?;
        let Html(html) = page(State(s.clone()), Extension(session()), Path(1)).await?;
        let html = html.replace("&#x2f;", "/");
        assert!(html.contains("<b>18</b>") && !html.contains("18.0"), "moyenne sans décimale inutile");
        assert_eq!(html.matches("class=\"page\"").count(), 2, "une page A4 par truie de la bande");
        assert!(html.contains("T-001") && html.contains("T-002") && !html.contains("T-AUTRE"));
        // IA du 12/02 (série 12-13/02) : mise-bas prévue 115 jours après.
        assert!(html.contains("07/06/2026"), "mise-bas prévue");
        assert!(html.contains("02/06/2026"), "entrée maternité prévue");
        assert!(html.contains("portée n° 2"));
        assert!(html.contains("VACCIN-X") && html.contains("FRPERE1"));
        assert!(html.contains("Nés totaux") && html.contains("Pertes de porcelets"));
        assert!(html.contains("window.print()"));
        let mut restreint = session();
        restreint.role = "engraisseur".into();
        assert!(page(State(s.clone()), Extension(restreint), Path(1)).await.is_err());
        assert!(page(State(s), Extension(session()), Path(99)).await.is_err());
        Ok(())
    }


}
