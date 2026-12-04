//! Page « Installations » : n'existe que dans la base qui possède la clé de
//! lecture du bilan (celle de l'auteur). Partout ailleurs : page introuvable.
use super::*;

pub(super) async fn page(
    State(state): State<AppState>,
    Extension(session): Extension<SessionData>,
) -> AppResult<Html<String>> {
    if !session.est_admin() {
        return Err(AppError::Forbidden);
    }
    let Some(cle) = crate::signal::cle_bilan(&state.pool).await else {
        return Err(AppError::NotFound);
    };
    let mut ctx = context(&session);
    match crate::signal::bilan(&cle).await {
        Ok(bilan) => {
            ctx.insert("bilan".into(), bilan);
        }
        Err(e) => {
            tracing::warn!(error=%e, "Bilan des installations illisible");
            ctx.insert("erreur".into(), json!("Le bilan n'a pas pu être lu sur eo-elevage.fr. Réessayez dans un moment."));
        }
    }
    render(&state, "installations.html", Value::Object(ctx))
}

