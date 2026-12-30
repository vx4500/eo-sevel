//! Accueil au choix (Paramètres → Page d'accueil, réglage `accueil_style`,
//! le même pour toute l'exploitation) : « classique » (dashboard.html),
//! « cockpit », « tournee » ou « flux ». Les trois nouvelles pages reprennent
//! le contexte du tableau de bord et y ajoutent salles, alertes, machine à
//! soupe et planning des bandes.

use super::*;
use chrono::Datelike;

pub(super) const STYLES: [(&str, &str); 4] = [
    ("classique", "Classique (tableau de bord actuel)"),
    ("cockpit", "Cockpit : tout sur une page"),
    ("tournee", "Ma tournée : salle par salle"),
    ("flux", "Flux : planning des bandes"),
];

pub(super) async fn style(pool: &SqlitePool) -> AppResult<String> {
    let v: Option<String> = sqlx::query_scalar("SELECT valeur FROM parametre WHERE cle='accueil_style'")
        .fetch_optional(pool)
        .await?
        .flatten();
    Ok(v.filter(|v| STYLES.iter().any(|(c, _)| c == v)).unwrap_or_else(|| "classique".into()))
}

/// Période des chiffres de l'accueil : semaine, mois, année (par défaut),
/// depuis le début, ou entre deux dates. `du` et `au` bornent les requêtes
/// (dates au format AAAA-MM-JJ, `du` vide = sans début).
pub(super) struct Periode {
    pub du: String,
    pub au: String,
    pub vue: Value,
}

pub(super) fn periode(q: &HashMap<String, String>, aujourd_hui: NaiveDate) -> Periode {
    const MOIS: [&str; 12] = ["janvier", "février", "mars", "avril", "mai", "juin", "juillet", "août", "septembre", "octobre", "novembre", "décembre"];
    let jour = |cle: &str| {
        q.get(cle)
            .and_then(|v| NaiveDate::parse_from_str(v, "%Y-%m-%d").ok())
            .filter(|d| (2000..=2100).contains(&d.year()))
    };
    let iso = |d: NaiveDate| d.format("%Y-%m-%d").to_string();
    let court = |d: NaiveDate| d.format("%d/%m/%Y").to_string();
    let repere = jour("ref").unwrap_or(aujourd_hui).min(aujourd_hui);
    let mut code = q.get("periode").map(String::as_str).unwrap_or("annee");
    let (mut du, mut au) = (jour("du"), jour("au"));
    if !["semaine", "mois", "tout", "dates"].contains(&code) || (code == "dates" && du.is_none() && au.is_none()) {
        code = "annee";
    }
    let (mut precedent, mut suivant) = (None, None);
    let (libelle, titre) = match code {
        "semaine" => {
            let lundi = repere - Duration::days(i64::from(repere.weekday().num_days_from_monday()));
            (du, au) = (Some(lundi), Some(lundi + Duration::days(6)));
            precedent = Some(lundi - Duration::days(7));
            suivant = Some(lundi + Duration::days(7));
            let nom = format!("sem. {}", lundi.iso_week().week());
            (nom.clone(), format!("{nom} · {} au {}", lundi.format("%d/%m"), court(lundi + Duration::days(6))))
        }
        "mois" => {
            let premier = repere.with_day(1).unwrap_or(repere);
            let apres = premier.checked_add_months(chrono::Months::new(1)).unwrap_or(premier);
            (du, au) = (Some(premier), apres.pred_opt());
            precedent = premier.checked_sub_months(chrono::Months::new(1));
            suivant = Some(apres);
            let nom = format!("{} {}", MOIS[premier.month0() as usize], premier.year());
            (nom.clone(), nom)
        }
        "tout" => {
            (du, au) = (None, None);
            ("au total".to_string(), "Depuis le début".to_string())
        }
        "dates" => {
            if let (Some(a), Some(b)) = (du, au) {
                if a > b {
                    (du, au) = (Some(b), Some(a));
                }
            }
            let titre = match (du, au) {
                (Some(a), Some(b)) => format!("Du {} au {}", court(a), court(b)),
                (Some(a), None) => format!("Depuis le {}", court(a)),
                (None, Some(b)) => format!("Jusqu’au {}", court(b)),
                (None, None) => unreachable!("sans date, la période retombe sur l’année"),
            };
            ("sur la période".to_string(), titre)
        }
        _ => {
            let an = repere.year();
            du = NaiveDate::from_ymd_opt(an, 1, 1);
            au = NaiveDate::from_ymd_opt(an, 12, 31);
            precedent = NaiveDate::from_ymd_opt(an - 1, 1, 1);
            suivant = NaiveDate::from_ymd_opt(an + 1, 1, 1);
            (an.to_string(), an.to_string())
        }
    };
    let vue = json!({
        "code": code,
        "court": libelle,
        "titre": titre,
        "du": du.map(iso),
        "au": au.map(iso),
        "precedent": precedent.map(iso),
        "suivant": suivant.filter(|d| *d <= aujourd_hui).map(iso),
    });
    Periode {
        du: du.map(iso).unwrap_or_default(),
        au: au.map(iso).unwrap_or_else(|| "9999-99-99".into()),
        vue,
    }
}

fn date(v: &Value) -> Option<NaiveDate> {
    v.as_str().and_then(parse_stored_date)
}

/// Frise des bandes : fenêtre de 18 mois (7 avant aujourd'hui, 11 après),
/// positions en % pour le gabarit.
fn fenetre() -> (NaiveDate, NaiveDate) {
    let today = Local::now().date_naive();
    let debut = (today - Duration::days(213)).with_day(1).unwrap_or(today);
    (debut, debut + Duration::days(548))
}

/// Position d'une date sur la frise, en %, ou rien si elle sort de la fenêtre.
pub(super) fn position_frise(d: NaiveDate) -> Option<f64> {
    let (debut, fin) = fenetre();
    (debut..=fin).contains(&d).then(|| (d - debut).num_days() as f64 / (fin - debut).num_days() as f64 * 100.0)
}

fn planning(bandes: &mut [Value]) -> Value {
    let today = Local::now().date_naive();
    let (debut, fin) = fenetre();
    let total = (fin - debut).num_days() as f64;
    let pct = |d: NaiveDate| (((d - debut).num_days() as f64 / total) * 100.0).clamp(0.0, 100.0);
    // Étapes (index dans `etapes`) qui bornent chaque période.
    let periodes = [
        ("Gestation", 0usize, 3usize, "gestation"),
        ("Maternité", 3, 5, "maternite"),
        ("Post-sevrage", 5, 6, "post-sevrage"),
        ("Engraissement", 6, 7, "engraissement"),
        ("Finition", 7, 8, "finition"),
    ];
    for b in bandes.iter_mut() {
        let etapes = b["etapes"].as_array().cloned().unwrap_or_default();
        let dates: Vec<Option<NaiveDate>> = etapes.iter().map(|e| date(&e["date"])).collect();
        let mut segments = Vec::new();
        for (nom, a, z, classe) in periodes {
            let (Some(Some(da)), Some(Some(dz))) = (dates.get(a), dates.get(z)) else { continue };
            let (l, r) = (pct(*da), pct(*dz));
            if r - l > 0.1 {
                segments.push(json!({"nom": nom, "classe": classe, "gauche": format!("{l:.2}"), "largeur": format!("{:.2}", r - l),
                    "passe": *dz < today, "en_cours": *da <= today && today < *dz, "du": da.to_string(), "au": dz.to_string()}));
            }
        }
        b["segments"] = Value::Array(segments);
        b["prochaine_pct"] = date(&b["prochaine_date"]).map(|d| json!(format!("{:.2}", pct(d)))).unwrap_or(Value::Null);
    }
    let mois_noms = ["janv.", "févr.", "mars", "avr.", "mai", "juin", "juil.", "août", "sept.", "oct.", "nov.", "déc."];
    let mut mois = Vec::new();
    let mut m = debut;
    while m < fin {
        let suivant = if m.month() == 12 { NaiveDate::from_ymd_opt(m.year() + 1, 1, 1) } else { NaiveDate::from_ymd_opt(m.year(), m.month() + 1, 1) }.unwrap_or(fin);
        let nom = if m.month() == 1 { format!("{} {}", mois_noms[0], m.year() % 100) } else { mois_noms[m.month0() as usize].to_string() };
        mois.push(json!({"nom": nom, "largeur": format!("{:.2}", pct(suivant.min(fin)) - pct(m))}));
        m = suivant;
    }
    json!({"mois": mois, "aujourdhui": format!("{:.2}", pct(today))})
}

/// Pastilles 💉/💊 des vaccins et soins du plan sanitaire sur la frise.
pub(super) async fn ajouter_soins(pool: &SqlitePool, bandes: &mut [Value]) -> AppResult<()> {
    let soins = super::conduite::soins_planning(pool).await?;
    let aujourdhui = Local::now().date_naive();
    // Produit, dose, voie et aiguille de chaque acte, pour la fenêtre du soin.
    let produits: HashMap<i64, String> = sqlx::query_as::<_, (i64, String, String, String, String, String)>(
        "SELECT id,COALESCE(produit,''),COALESCE(dose,''),COALESCE(unite,''),COALESCE(voie,''),COALESCE(aiguille,'') FROM acteprotocole",
    )
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|(id, produit, dose, unite, voie, aiguille)| {
        let mut morceaux = Vec::new();
        if !produit.is_empty() {
            morceaux.push(format!("Produit : {produit}"));
        }
        if !dose.is_empty() {
            morceaux.push(format!("Dose : {dose} {unite}").trim_end().to_string());
        }
        if !voie.is_empty() {
            morceaux.push(format!("Voie : {voie}"));
        }
        if !aiguille.is_empty() {
            morceaux.push(format!("Aiguille : {aiguille}"));
        }
        (id, morceaux.join(" · "))
    })
    .collect();
    for b in bandes.iter_mut() {
        // Repères 💉/💊 sur la frise, regroupés quand ils tombent à moins
        // de 3 % de largeur (≈ 16 jours) les uns des autres.
        let mut groupes: Vec<(f64, f64, Vec<&Value>)> = Vec::new();
        for s in soins.iter().filter(|s| s["bande_id"] == b["id"]) {
            let Some(pct) = s["date"].as_str().and_then(parse_stored_date).and_then(position_frise) else { continue };
            match groupes.last_mut() {
                Some((debut, fin, liste)) if pct - *debut < 3.0 => {
                    *fin = pct;
                    liste.push(s);
                }
                _ => groupes.push((pct, pct, vec![s])),
            }
        }
        let marques: Vec<Value> = groupes
            .into_iter()
            .map(|(debut, fin, liste)| {
                let vaccins = liste.iter().filter(|s| s["vaccin"] == true).count();
                let soins_n = liste.len() - vaccins;
                let nombre = |icone: &str, n: usize| match n {
                    0 => String::new(),
                    1 => icone.to_string(),
                    n => format!("{icone}{n}"),
                };
                let texte = [nombre("💉", vaccins), nombre("💊", soins_n)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ");
                let titre = liste
                    .iter()
                    .map(|s| format!("{} — {} : {}", s["date"].as_str().and_then(parse_stored_date).map(|d| d.format("%d/%m/%Y").to_string()).unwrap_or_default(), s["type"].as_str().unwrap_or(""), s["etat"].as_str().unwrap_or("")))
                    .collect::<Vec<_>>()
                    .join("\n");
                let details: Vec<Value> = liste
                    .iter()
                    .map(|s| json!({
                        "info": s["acte_id"].as_i64().and_then(|a| produits.get(&a)).cloned().unwrap_or_default(), "acte_id": s["acte_id"], "bande_id": s["bande_id"], "qui": s["qui"], "nombre": s["nombre"],
                        "libelle": s["type"], "etat": s["etat"], "vaccin": s["vaccin"],
                        "fait": s["fait"] == true && s["a_verifier"] != true, "en_retard": s["en_retard"],
                        "date": s["date"].as_str().and_then(parse_stored_date).map(|d| d.format("%d/%m/%Y").to_string()),
                    }))
                    .collect();
                json!({
                    "details": details,
                    "bande": b["code"],
                    "pct": format!("{:.2}", (debut + fin) / 2.0),
                    "texte": texte,
                    "titre": titre,
                    "fait": liste.iter().all(|s| s["fait"] == true && s["a_verifier"] != true),
                    "en_retard": liste.iter().any(|s| s["en_retard"] == true),
                    "a_faire": liste.iter().any(|s| s["fait"] != true && s["date"].as_str().and_then(parse_stored_date).is_some_and(|d| d <= aujourdhui)),
                    "a_verifier": liste.iter().any(|s| s["a_verifier"] == true),
                })
            })
            .collect();
        b["soins"] = Value::Array(marques);
    }
    Ok(())
}

/// Lignes « Cochettes » de la frise : par insémination visée, les périodes de
/// croissance, d'acclimatation et de flushing ; les cochettes sans date de
/// naissance gardent une barre d'attente ou de préparation.
pub(super) async fn frise_cochettes(pool: &SqlitePool) -> AppResult<Vec<Value>> {
    const COCHETTES: &str = "t.reformee=0 AND COALESCE(t.rang,0)=0 AND t.num_travail<>'NULL-SOW' \
        AND NOT EXISTS(SELECT 1 FROM evenement e WHERE e.truie_id=t.id AND e.type='ia')";
    db::cochette_preparation_table(pool).await?;
    db::cochette_possible_table(pool).await?;
    let today = Local::now().date_naive();
    let (debut, fin) = fenetre();
    let pct = |d: NaiveDate| ((d - debut).num_days() as f64 / (fin - debut).num_days() as f64 * 100.0).clamp(0.0, 100.0);
    let segment = |du: NaiveDate, au: NaiveDate, nom: String, classe: &str| json!({"nom": nom, "classe": classe, "du": du.to_string(), "au": au.to_string(),
        "passe": au < today, "en_cours": du <= today && today < au,
        "gauche": format!("{:.2}", pct(du)), "largeur": format!("{:.2}", (pct(au) - pct(du)).max(0.6))});
    let cal = super::conseil_bande::calendrier(pool).await?;
    let gestation = load_band_schedule(pool).await?.gestation();
    let ia_de = |date_mb: Option<&str>| date_mb.and_then(parse_stored_date).map(|mb| mb - Duration::days(gestation)).filter(|ia| *ia >= today);

    // Cochettes (et futures cochettes possibles) dont la naissance est connue,
    // avec la bande visée quand elle a été choisie.
    let connues: Vec<(String, Option<i64>, Option<String>, Option<String>, i64)> = sqlx::query_as(&format!(
        "SELECT date(t.date_naissance),b.id,b.code,date(b.date_mb),0 FROM truie t LEFT JOIN cochette_preparation p ON p.truie_id=t.id LEFT JOIN bande b ON b.id=p.bande_id WHERE {COCHETTES} AND date(t.date_naissance) IS NOT NULL \
         UNION ALL SELECT date(p.date_naissance),NULL,NULL,NULL,1 FROM cochette_possible c JOIN porccharcutier p ON p.id=c.porc_id WHERE p.date_mort IS NULL AND date(p.date_naissance) IS NOT NULL"))
        .fetch_all(pool)
        .await?;
    // Clé : date d'IA, bande, « possible » → (id de bande, naissance la plus
    // ancienne, effectif).
    let mut groupes: std::collections::BTreeMap<(NaiveDate, String, i64), (i64, NaiveDate, i64)> = Default::default();
    for (naissance, bande_id, code, date_mb, possible) in connues {
        let Some(naissance) = parse_stored_date(&naissance) else { continue };
        let choisie = ia_de(date_mb.as_deref()).zip(code).map(|(ia, code)| (bande_id.unwrap_or(0), code, ia));
        let Some((id, code, ia)) = choisie.or_else(|| cal.conseil(naissance).map(|(code, ia, existe)| {
            let code = if existe { code } else { format!("{code} à venir").trim().to_string() };
            (0, code, ia)
        })) else { continue };
        let g = groupes.entry((ia, code, possible)).or_insert((id, naissance, 0));
        g.1 = g.1.min(naissance);
        g.2 += 1;
    }
    let mut lignes = Vec::new();
    for ((ia, code, possible), (bande_id, naissance, n)) in groupes {
        let effectif = if possible == 1 { format!("{n} possible(s)") } else { format!("{n}") };
        let segments: Vec<Value> = super::conseil_bande::periodes(naissance, ia, cal.acclimatation, cal.flushing)
            .into_iter()
            .filter(|p| p.3 > debut && p.2 < fin)
            .map(|(nom, classe, du, au)| segment(du, au, nom.to_string(), classe))
            .collect();
        lignes.push(json!({"stade": format!("{effectif} → {code}"), "bande_id": bande_id, "code": code, "segments": segments,
            "ia": ia.to_string(), "ia_pct": position_frise(ia).map(|p| format!("{p:.2}"))}));
    }

    // Sans date de naissance : attente, puis préparation déclarée.
    let (attente, depuis): (i64, Option<String>) = sqlx::query_as(&format!("SELECT COUNT(*),MIN(t.date_entree) FROM truie t WHERE {COCHETTES} AND date(t.date_naissance) IS NULL AND NOT EXISTS(SELECT 1 FROM cochette_preparation p WHERE p.truie_id=t.id)"))
        .fetch_one(pool)
        .await?;
    if attente > 0 {
        let du = depuis.as_deref().and_then(parse_stored_date).unwrap_or(today);
        lignes.push(json!({"stade": "sans date de naissance", "bande_id": 0, "code": "", "segments": [segment(du, today, format!("{attente} en attente"), "cochette")]}));
    }
    let lots: Vec<(String, Option<i64>, Option<String>, Option<String>, i64)> = sqlx::query_as(&format!("SELECT p.date_debut,b.id,b.code,date(b.date_mb),COUNT(*) FROM cochette_preparation p JOIN truie t ON t.id=p.truie_id LEFT JOIN bande b ON b.id=p.bande_id WHERE {COCHETTES} AND date(t.date_naissance) IS NULL GROUP BY p.date_debut,b.id ORDER BY p.date_debut"))
        .fetch_all(pool)
        .await?;
    for (date_debut, bande_id, code, date_mb, n) in lots {
        let Some(du) = parse_stored_date(&date_debut) else { continue };
        let ia = ia_de(date_mb.as_deref()).filter(|ia| *ia > du);
        let nom = match &code {
            Some(code) => format!("Préparation · {n} → {code}"),
            None => format!("Préparation · {n}"),
        };
        lignes.push(json!({"stade": "en préparation", "bande_id": bande_id.unwrap_or(0), "code": code.unwrap_or_default(),
            "segments": [segment(du, ia.unwrap_or_else(|| today.max(du + Duration::days(7))), nom, "cochette")],
            "ia": ia.map(|d| d.to_string()), "ia_pct": ia.and_then(position_frise).map(|p| format!("{p:.2}"))}));
    }
    Ok(lignes)
}

/// Frise des bandes actives pour une page qui n'a pas le contexte du tableau
/// de bord (Places et flux) : mêmes vues de bande, mêmes segments.
pub(super) async fn frise_bandes(pool: &SqlitePool) -> AppResult<(Value, Vec<Value>)> {
    let schedule = load_band_schedule(pool).await?;
    let mut bandes = Vec::new();
    for band in sqlx::query_as::<_, Bande>(BAND_SELECT_ACTIVE).fetch_all(pool).await? {
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM truie WHERE bande_code=? AND reformee=0")
            .bind(&band.code)
            .fetch_one(pool)
            .await?;
        let flux = band_flow_summary(pool, &band).await?;
        let actual_stage = actual_band_stage(pool, &band).await?;
        let reproduction = band_reproduction_stats(pool, &band).await?;
        bandes.push(serde_json::to_value(band_view(&band, count, schedule, flux, actual_stage, reproduction)).unwrap_or_default());
    }
    let frise = planning(&mut bandes);
    ajouter_soins(pool, &mut bandes).await?;
    Ok((frise, bandes))
}

pub(super) async fn enrichir(pool: &SqlitePool, ctx: &mut Map<String, Value>, mut bandes: Vec<Value>) -> AppResult<()> {
    // Salles suivies par la régulation, avec les animaux présents.
    let mut presents: HashMap<i64, Vec<String>> = HashMap::new();
    for b in bandes.iter_mut() {
        let porcs: i64 = b["flux"]["emplacements"].as_array().into_iter().flatten()
            .filter(|e| e["animaux"] == "Porcs").filter_map(|e| e["effectif"].as_i64()).sum();
        b["porcs"] = json!(porcs);
    }
    for b in &bandes {
        let code = b["code"].as_str().unwrap_or("").to_string();
        for e in b["flux"]["emplacements"].as_array().into_iter().flatten() {
            if e["animaux"] != "Porcs" {
                continue;
            }
            if let Some(id) = e["salle_id"].as_i64() {
                let codes = presents.entry(id).or_default();
                if !codes.contains(&code) {
                    codes.push(code.clone());
                }
            }
        }
    }
    let mut salles = rows_to_json(
        sqlx::query(
            "SELECT s.id,s.nom,e.t,e.h,e.consigne,e.ventil,e.sonde_ok,e.ts FROM ambiance_etat e JOIN salle s ON s.id=e.salle_id \
             ORDER BY s.ordre,length(s.nom),s.nom",
        )
        .fetch_all(pool)
        .await?,
    )?;
    for s in salles.iter_mut() {
        let id = s["id"].as_i64().unwrap_or(0);
        // Le nombre vient du même comptage que « Mes salles » ; les emplacements
        // des bandes ne servent qu'à nommer les lots de porcs.
        let (truies, porcs) = super::salles::animaux(pool, id).await?;
        let mut codes: Vec<String> = sqlx::query_scalar(
            "SELECT DISTINCT t.bande_code FROM truie t LEFT JOIN casesalle c ON c.id=t.case_id \
             WHERE t.reformee=0 AND COALESCE(c.salle_id, t.salle_id)=? AND COALESCE(t.bande_code,'')<>'' ORDER BY 1",
        )
        .bind(id)
        .fetch_all(pool)
        .await?;
        if porcs > 0 {
            for code in presents.get(&id).into_iter().flatten() {
                if !codes.contains(code) {
                    codes.push(code.clone());
                }
            }
        }
        let vide = super::salles::inoccupee(pool, id).await?;
        s["truies"] = json!(truies);
        s["porcs"] = json!(porcs);
        s["effectif"] = json!(truies + porcs);
        s["bandes"] = json!(codes.join(", "));
        s["bandes_liste"] = json!(codes);
        let ecart = match (s["t"].as_f64(), s["consigne"].as_f64()) {
            (Some(t), Some(c)) if c > 0.0 => Some(((t - c) * 10.0).round() / 10.0),
            _ => None,
        };
        s["ecart"] = json!(ecart);
        s["hors_consigne"] = json!(!vide && ecart.is_some_and(|e| e.abs() >= 3.0));
    }
    // Salles occupées d'abord (ordre de la tournée), puis les vides.
    salles.sort_by_key(|s| (s["effectif"].as_i64().unwrap_or(0) == 0) as u8);
    ctx.insert("salles_suivies".into(), Value::Array(salles));

    let alertes = farm_alerts(pool).await?;
    ctx.insert("alertes_elevage".into(), alertes);

    let soupe = if !crate::offre::en_ligne() && module_actif(pool, "module_machine_soupe", false).await? {
        sqlx::query_as::<_, (i64, i64, i64, i64)>("SELECT ts,phase,poids,cumul FROM soupe_etat WHERE id=1")
            .fetch_optional(pool)
            .await?
            .map(|(ts, phase, poids, cumul)| json!({"ts": ts, "phase": crate::soupe::libelle_phase(phase), "en_cours": phase != 0, "poids": poids, "cumul": cumul}))
            .unwrap_or_else(|| json!({"phase": "Pas encore de nouvelles", "en_cours": false}))
    } else {
        Value::Null
    };
    ctx.insert("soupe".into(), soupe);

    let frise = planning(&mut bandes);
    ajouter_soins(pool, &mut bandes).await?;
    ctx.insert("frise".into(), frise);
    ctx.insert("frise_cochettes".into(), Value::Array(frise_cochettes(pool).await?));
    let mut interventions: Vec<Value> = bandes
        .iter()
        .filter(|b| b["prochaine_date"].is_string())
        .map(|b| json!({"bande_id": b["id"], "code": b["code"], "nom": b["prochaine"], "date": b["prochaine_date"], "delai": b["prochaine_delai"], "urgence": b["urgence"]}))
        .collect();
    interventions.sort_by(|a, b| a["date"].as_str().cmp(&b["date"].as_str()));
    ctx.insert("interventions".into(), Value::Array(interventions));
    // Effectifs par stade pour la page Flux.
    let mut stades: Vec<(String, i64, Vec<String>)> = Vec::new();
    for b in &bandes {
        let st = b["stade"].as_str().unwrap_or("—").to_string();
        let n = b["truies"].as_i64().unwrap_or(0) + b["porcs"].as_i64().unwrap_or(0);
        let code = b["code"].as_str().unwrap_or("").to_string();
        match stades.iter_mut().find(|s| s.0 == st) {
            Some(s) => {
                s.1 += n;
                s.2.push(code);
            }
            None => stades.push((st, n, vec![code])),
        }
    }
    ctx.insert(
        "stades".into(),
        Value::Array(stades.into_iter().map(|(s, n, c)| json!({"stade": s, "animaux": n, "bandes": c.join(", ")})).collect()),
    );
    ctx.insert("bandes".into(), Value::Array(bandes));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn la_frise_place_chaque_periode_dans_la_fenetre() {
        let today = Local::now().date_naive();
        let d = |j: i64| json!((today + Duration::days(j)).to_string());
        let mut bandes = vec![json!({
            "code": "T", "prochaine_date": d(10),
            "etapes": [{"date": d(-100)}, {"date": d(-72)}, {"date": d(-72)}, {"date": d(10)}, {"date": d(15)}, {"date": d(43)}, {"date": d(86)}, {"date": d(155)}, {"date": d(230)}]
        })];
        let f = planning(&mut bandes);
        let segs = bandes[0]["segments"].as_array().unwrap();
        assert_eq!(segs.len(), 5);
        assert_eq!(segs[0]["nom"], "Gestation");
        let auj: f64 = f["aujourdhui"].as_str().unwrap().parse().unwrap();
        assert!(auj > 30.0 && auj < 45.0);
        let total: f64 = f["mois"].as_array().unwrap().iter().map(|m| m["largeur"].as_str().unwrap().parse::<f64>().unwrap()).sum();
        assert!((total - 100.0).abs() < 0.5);
    }

    #[test]
    fn periodes_des_chiffres() {
        let jour = NaiveDate::from_ymd_opt(2026, 12, 30).unwrap();
        let p = |paires: &[(&str, &str)]| {
            let q = paires.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
            let p = periode(&q, jour);
            (p.du, p.au, p.vue)
        };
        let (du, au, vue) = p(&[]);
        assert_eq!((du.as_str(), au.as_str()), ("2026-01-01", "2026-12-31"));
        assert_eq!(vue["precedent"], "2025-01-01");
        assert!(vue["suivant"].is_null());
        let (du, au, vue) = p(&[("periode", "semaine")]);
        assert_eq!((du.as_str(), au.as_str()), ("2026-12-28", "2027-01-03"));
        assert_eq!(vue["court"], "sem. 53");
        let (du, au, vue) = p(&[("periode", "mois"), ("ref", "2026-02-15")]);
        assert_eq!((du.as_str(), au.as_str()), ("2026-02-01", "2026-02-28"));
        assert_eq!(vue["court"], "février 2026");
        assert_eq!(vue["suivant"], "2026-03-01");
        let (du, au, _) = p(&[("periode", "tout")]);
        assert_eq!((du.as_str(), au.as_str()), ("", "9999-99-99"));
        let (du, au, vue) = p(&[("periode", "dates"), ("du", "2026-12-15"), ("au", "2026-12-01")]);
        assert_eq!((du.as_str(), au.as_str()), ("2026-12-01", "2026-12-15"));
        assert_eq!(vue["titre"], "Du 01/12/2026 au 15/12/2026");
        let (du, au, _) = p(&[("periode", "dates"), ("du", "2026-12-01"), ("au", "")]);
        assert_eq!((du.as_str(), au.as_str()), ("2026-12-01", "9999-99-99"));
        // Saisie inutilisable : on retombe sur l'année en cours.
        assert_eq!(p(&[("periode", "dates"), ("du", "n'importe")]).2["code"], "annee");
        assert_eq!(p(&[("periode", "xx"), ("ref", "2999-01-01")]).0, "2026-01-01");
    }

    /// Rend les quatre accueils sur une copie de la base réelle et les écrit
    /// dans le dossier de la copie (accueil_<style>.html) :
    /// `EO_TEST_BASE=/var/tmp/copie/elevage.db cargo test -- --ignored accueils_sur_copie`.
    #[tokio::test]
    #[ignore]
    async fn accueils_sur_copie_de_la_base_reelle() -> anyhow::Result<()> {
        let chemin = std::env::var("EO_TEST_BASE")?;
        let options = sqlx::sqlite::SqliteConnectOptions::new().filename(&chemin).foreign_keys(true);
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect_with(options).await?;
        crate::db::init(&pool).await?;
        let state = AppState::new(
            Config { bind: "127.0.0.1:8080".parse()?, db_path: chemin.clone().into(), secure_cookies: false },
            pool,
            crate::templates::build()?,
        );
        let dossier = std::path::Path::new(&chemin).parent().unwrap().to_path_buf();
        for (code, _) in STYLES {
            sqlx::query("INSERT INTO parametre(cle,valeur) VALUES('accueil_style',?) ON CONFLICT(cle) DO UPDATE SET valeur=excluded.valeur")
                .bind(code).execute(&state.pool).await?;
            let r = dashboard(State(state.clone()), Extension(super::super::documents::tests::session()), Query(Default::default())).await?;
            assert_eq!(r.status(), StatusCode::OK, "{code}");
            let html = String::from_utf8(axum::body::to_bytes(r.into_body(), usize::MAX).await?.to_vec())?;
            std::fs::write(dossier.join(format!("accueil_{code}.html")), &html)?;
        }
        Ok(())
    }
}

/// `EO_TEST_BASE=/var/tmp/copie.db cargo test planning_sur_copie -- --ignored --nocapture`
#[cfg(test)]
mod tests_planning_copie {
    #[tokio::test]
    #[ignore]
    async fn planning_sur_copie() -> anyhow::Result<()> {
        let chemin = std::env::var("EO_TEST_BASE")?;
        let pool = sqlx::sqlite::SqlitePoolOptions::new().max_connections(1).connect(&format!("sqlite://{chemin}?mode=ro")).await?;
        let (frise, bandes) = super::frise_bandes(&pool).await.map_err(|e| anyhow::anyhow!("{e:?}"))?;
        let env = crate::templates::build()?;
        let page = env.get_template("planning.html")?.render(serde_json::json!({
            "session": {"pages": []}, "frise": frise, "frise_bandes": bandes, "evenements": [], "taches": [], "echeances": []
        }))?;
        let debut = page.find("Les bandes en détail").unwrap();
        let extrait: String = page[debut..].chars().take(3000).collect();
        println!("{extrait}");
        assert!(page.contains("<em>Gestation</em>") && page.contains("en cours"));
        Ok(())
    }
}
