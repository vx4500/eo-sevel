# EO-Suivi Élevage Rust — État du projet

Version actuelle : **2.144.0** — bande à archiver depuis son menu ; accueil : chiffres par semaine, mois, année, depuis le début ou entre deux dates ; caméras : masque dessiné sur l’image (rien n’y est détecté), SMS seulement pour une personne reconnue assez sûrement, aux heures choisies, au plus un toutes les 30 min ; ventilation : l’humidité n’ajoute plus rien quand la salle a froid ; réglage « Jour du sevrage » : le calendrier place les sevrages le jour de semaine choisi, les IA des sevrées le lundi suivant ; EDF Tempo sur le plan : toucher l’encart montre les jours passés et restants par couleur ; factures d’eau dans Économie : saisie, partage entre les bandes selon les animaux présents pendant la période consommée, résultat par bande, fiche de bande et marge partielle ; ventilation mini et maxi au choix et bouton « Maxi 24 h » sur le Plan, la page Ambiance et la fiche de salle ; vitesse à la main et seuils d’alerte des sondes hors salle à taper au clavier ; fiche des sondes hors salle (frigo) sur le Plan avec seuils d’alerte − / + ; ventilation à la main aussi quand le variateur n’annonce pas sa vitesse ; dans une salle sans régulation, le ventilateur à variateur se règle à la main depuis le Plan ; sur le Plan, la consigne, le seuil d’hygrométrie et la ventilation d’une salle se règlent avec des boutons − / + ; nouvelle fiche salle sur le Plan, mesures sur les petits encarts ; la démo montre des vaccins à faire ; même comptage des animaux sur l’accueil et « Mes salles » ; vente directe accessible sur téléphone ; affichage corrigé (insémination, fiche truie, soins en retard) ; ambiance des salles réductible sur l’accueil ; bouton « Scanner un médicament » dans la saisie rapide ; le logiciel s’installe comme une application sur le téléphone depuis Chrome (nom, icônes, plein écran) ; cinq correctifs de la relecture ; périodes des cochettes sur la frise jusqu’à l’insémination visée ; saisie RFID groupée des porcelets, futures cochettes et bande conseillée ; ligne Cochettes sur la frise, salle vide sans alarmes d’ambiance ; fenêtre de déclaration au clic sur la frise, cochettes en préparation (Génétique avancée) ; tableau Aliment du pilotage économique plus compact ; choix des bandes d'une facture limité aux sites cochés ; ancien nom de bande sur la fiche, soins « Plus tard » et point orange sur l'accueil ; porcelets présents sur la page Bandes, bilan des départs prévus, porcs par site sur les bandes.


Version Rust 2.144.0 : le menu « Actions sur la bande » propose « Archiver la bande » (ou « Désarchiver la bande »), avec confirmation et avertissement s’il reste des porcs comptés ; l’action est notée dans le journal. Point isolé retiré du menu et fil d’Ariane corrigé.

Version Rust 2.143.0 : sur l’accueil (cockpit, flux et classique), un choix de période (semaine, mois, année, tout, ou du … au …) commande porcs vendus, prix HT, pertes, marge partielle et moyenne des 5 dernières ventes à la fin de la période. La marge suit désormais la période (par défaut l’année en cours ; « Tout » donne l’ancien cumul). Les truies actives restent celles du jour.

Version Rust 2.142.0 : caméras : colonne camera.masque (rectangles « x,y,l,h » en fractions, dessinés dans les réglages de la caméra ; un objet à 60 % ou plus dans le masque est ignoré), colonnes sms_debut / sms_fin (vides : à toute heure), SMS à partir d’un score de 0,65 (photo dès 0,5), au plus un toutes les 30 min ; regul_core : le supplément d’humidité est entier à la consigne et s’efface à 1 °C en dessous.

Version Rust 2.141.0 : réglage « Jour du sevrage » : le calendrier place les sevrages le jour de semaine choisi, les IA des sevrées le lundi suivant (réglage jour_sevrage, 0 = à l’âge prévu, 1 = lundi … 7 = dimanche ; BandSchedule::date_sevrage et pour(date_mb) ; calendrier, travail de la semaine, fiche et frise de bande, page de sevrage, MCP). La page Vaccination, l’affectation des achats et la GTE restent à l’âge réglé.

Version Rust 2.140.0 : EDF Tempo sur le plan : toucher l’encart montre les jours passés et restants par couleur (tempo::bilan lit api-couleur-tempo.fr/api/stats, gardé en mémoire, redemandé au plus tous les quarts d’heure).

Version Rust 2.139.0 : factures d’eau dans Économie : saisie, partage entre les bandes selon les animaux présents pendant la période consommée, résultat par bande, fiche de bande et marge partielle (tables achateau et affectationeau, migration 0049, affectation::repartir_eau, routes /economique/eau). La page GTE, l’import PDF et l’outil MCP enregistrer_achat ne traitent pas encore l’eau.

Version Rust 2.138.0 : ventilation mini et maxi au choix et bouton « Maxi 24 h » sur le Plan, la page Ambiance et la fiche de salle ; vitesse à la main et seuils d’alerte des sondes hors salle à taper au clavier (mcp::poser_forcage / lever_forcage partagés avec plan_elevage::ventilation_maxi, champs maxi24/mini/maxi de /ambiance/plan/salle/{id}/reglage, colonne ambiance_salle.courbe_ecart_maxi, static/ventil.js).
Version Rust 2.137.0 : fiche des sondes hors salle (frigo) sur le Plan avec seuils d’alerte − / + ; ventilation à la main aussi quand le variateur n’annonce pas sa vitesse (route /ambiance/plan/sonde/{ieee}/seuils, zigbee_appareil.t_min/t_max, journal « seuils_sonde » ; alarmes des sondes sans salle affichées sur le Plan).
Version Rust 2.136.0 : dans une salle sans régulation, le ventilateur à variateur se règle à la main depuis le Plan (plan_elevage::commander_vitesse, file zigbee_commande ; salle inactive avec point « ventilation » Zigbee ; refusé si eo-regul ne tourne pas ; journal « ventilation_manuelle »).
Version Rust 2.135.0 : sur le Plan, la consigne, le seuil d’hygrométrie et la ventilation d’une salle se règlent avec des boutons − / + — colonnes ambiance_salle.courbe_ecart et courbe_ecart_ventil (db::colonnes_ecart_courbe), appliquées par eo-regul (regul_core::appliquer_ecarts) : la salle garde sa courbe ; changer de courbe remet les écarts à zéro. Scan pharmacie réparé : la page envoyait un multipart à une route Form (415).
Version Rust 2.134.0 : nouvelle fiche salle sur le Plan, mesures sur les petits encarts ; la démo montre des vaccins à faire — demo_portal::sanitaire_demo (3 actes fictifs, seulement si la démo n’en a aucun) ; plan : « inoccupee » par salle, bande masquée sans porc hors maternité, consigne tracée sur la courbe de température.
Version Rust 2.133.0 : même comptage des animaux sur l’accueil et « Mes salles » ; vente directe accessible sur téléphone ; affichage corrigé (insémination, fiche truie, soins en retard) — salles::animaux et salles::inoccupee partagés avec l’accueil ; une salle vide n’est plus signalée hors consigne.
Version Rust 2.132.0 : ambiance des salles réductible sur l’accueil ; bouton « Scanner un médicament » dans la saisie rapide (accueil Cockpit, choix gardé par appareil ; salles hors consigne signalées quand le bloc est réduit).
Version Rust 2.131.0 : le logiciel s’installe comme une application sur le téléphone depuis Chrome (nom, icônes, plein écran) — static/appli.webmanifest et icônes appli-*.png, liés dans base.html.
Version Rust 2.130.0 : relecture du 23/12 — adresses e-mail de vente directe contrôlées ; correction de mise-bas qui garde les pertes saisies ensuite (colonne perteporcelet.origine) ; session_web interdite à l’assistant et au connecteur ; salle vide : les portées non sevrées comptent ; clé de l’automate retirée des erreurs et des messages enregistrés.
Version Rust 2.129.0 : frise — une ligne « Cochettes » par insémination visée : Croissance, Acclimatation (parametre cochette_acclimatation_j, 42 j), Flushing (cochette_flushing_j, 14 j), repère à l’IA ; cochettes sans date de naissance : barre d’attente ou de préparation.
Version Rust 2.128.0 : saisie groupée de porcelets (boucles lues une par ligne, ou nombre sans boucle) sur RFID et Cochettes ; femelles « futures cochettes possibles » (table cochette_possible, migration 0048) à garder sous un numéro ou écarter ; bande conseillée d’après la naissance et l’âge visé à la 1re IA (parametre cochette_age_ia_j, 240 j), bandes à venir projetées avec intervalle_bandes_j et nombre_bandes.
Version Rust 2.127.0 : frise — ligne « Cochettes » (Génétique avancée : en attente, puis préparation avec la bande visée) ; salle sans aucun animal (truie, verrat, porc) et sans préconditionnement : alarmes d’ambiance fermées et non ouvertes, ventilation à « Ventilation quand la salle est vide » si saisie (champ ajouté dans Consigne), sinon régulation normale ; les pannes d’appareil et de liaison restent signalées.
Version Rust 2.126.0 : frise des bandes — clic sur le rond de la prochaine étape ou sur une période : fenêtre avec la page de l’opération (inséminations, déplacement, mises-bas, sevrage, départs), « ✓ Enregistré », accueil rechargé à la fermeture ; page Cochettes — cochettes en préparation (date, bande visée) quand la Génétique avancée est active (migration 0047).
Version Rust 2.125.2 : pilotage économique, onglet Aliment — une ligne par livraison (date, fournisseur, facture, produit et sites, tonnage, HT, bandes et actions côte à côte) ; « proposition automatique » affichée « auto ».
Version Rust 2.125.1 : import de facture — seules les bandes présentes sur les sites cochés sont proposées (avec leur nombre d'animaux), liste recalculée au changement de site, de date ou de destination ; liste « Autres bandes » retirée aussi de Pilotage économique.
Version Rust 2.125.0 : fiche bande — ancien nom affiché sous le nom actuel (journal des renommages) ; accueil — point orange clignotant pour un soin à faire, fenêtre avec produit, dose, voie, aiguille et animaux à traiter, boutons « Validé » et « Plus tard » (report au lendemain, table soin_report, migration 0046).
Version Rust 2.124.3 : porcelets présents dans la colonne « Porcelets / porcs » de la page Bandes ; planning des départs qui retire les départs confirmés non encore couverts par un bon ; bande affichée avec le nombre de porcs sur chaque site (« Basse Chevrie : n porcs · La Berru : n porcs ») dans la page Bandes et le choix des bandes d'une facture.
Version Rust 2.124.2 : départs prévus — le formulaire demande les porcs par case et par bande, et la sortie enregistre ces lignes.
Version Rust 2.124.1 : navigation — doublon Assistant retiré, libellés « Contact et diagnostic » et « Économie », aria-haspopup sur les rubriques ; test de navigation mis à jour.
Version Rust 2.124.0 : jetons dans l’en-tête (x-jeton pour la soupe, Authorization: Bearer pour le MCP) ; erreurs du journal signalées au lieu d’être ignorées ; en-têtes HSTS et Content-Security-Policy-Report-Only (main.rs).

Version Rust 2.123.0 : routes/pertes_bande.rs (pertes_de_la_bande), bloc « Pertes » de templates/bande.html (id=pertes). Sources : perteporcelet (bande_id), sortienourrice type perte (portée source de la bande), declarationmort (bande_code ; stade libre lu par stade_depuis_libelle, sinon case, sinon avant le 1er sevrage = maternité ; une déclaration sans stade ou de maternité doublant une perteporcelet même jour et même motif est écartée), porccharcutier (date_mort, stade tiré de structure), mouvementstock codes IFIP 39 (PS) et 49 (engr). Par jour et par stade, seule la source qui compte le plus est gardée (retenir_sans_doublon : le fichier des porcs et le stock importés décrivent les mêmes morts). Maternité : toutes portées sevrées → total = max(détail, bilan portee_effectif nés vifs + adoptés − retirés − sevrés), écart montré « sans détail ». Taux : maternité / nés vifs, PS / sevrés, engraissement / (sevrés − morts PS), truies mortes (statut morte ou motif mort/euthan/accident, dernier événement avant la sortie dans la bande) / truies ayant un événement dans la bande. Vérifié sur copie de la base : B1.05 = 99 (63 détaillés + 36) · 23 · 5 · 1 truie. Tests routes::pertes_bande::tests (3).


Version Rust 2.122.0 : migrations/0045_camera_zone_ignoree.sql (camera_zone_ignoree : camera_id, genre, boîte x/y/l/h, passage_id, indice). routes/cameras.rs : classer un véhicule « À ignorer » (nommer_vehicule) retient son endroit (ignorer_endroit, sans doublon) et efface les passages de la caméra où il n'y avait que des objets ignorés (effacer_passages_ignores, exemples nommés gardés) ; un autre type le retire. La boucle de détection retire les objets de même famille qui recouvrent un endroit ignoré à plus de 65 % (sans_zones_ignorees, Surveillee.zones) ; les personnes ne sont jamais concernées par un endroit de véhicule. Page Passages : liste « Endroits ignorés » et POST /equipements/cameras/zone/{id}/supprimer (« Ne plus ignorer », le véhicule redevient non nommé). db::zones_ignorees_camera : à la création de la table, reprend les objets déjà classés « À ignorer » au moins 3 fois au même endroit (reprendre_endroits_classes). Pourquoi pas un seuil ou une règle d'immobilité : rejoué sur les passages réels, le bac montait à 72 % et une règle « véhicule immobile » aurait aussi supprimé les retours d'une vraie voiture garée à sa place habituelle. Tests un_objet_classe_a_ignorer_ne_fait_plus_de_photo, classer_a_ignorer_efface_ses_photos_et_coupe_la_detection_a_cet_endroit.


Version Rust 2.121.0 : délai entre deux comptages de l'inventaire tournant, paramètre inventaire_tournant_delai_jours (30 par défaut, 0–365), appliqué aux produits et aux cases (inventaire_tournant.rs, inventaire_cases.rs, parity.rs, parametres.html).

Version Rust 2.120.1 : « case » ajouté seulement devant un nom de case qui commence par un chiffre (inventaire_cases.rs, conduite_semaine.html).

Version Rust 2.120.0 : migrations/0044_inventaire_cases.sql (inventairetournantcase) ; routes/inventaire_cases.rs — attendu_case (truies, verrats, porcelets sous la mère, porcs via inventaire::porcs_case_au), choix des cases comptées il y a le plus longtemps (cases vides ignorées), compter (les porcs comptés remplacent l'effectif via inventairecase), « Compter une autre case », réglage Cases par jour. inventaire_tournant.rs : suivre_les_sacs (aliments livrés en sacs suivis d'office), message plus clair. conduite_semaine.html : pastille « N truies à faire », étapes ① ② ③, « Gestante, case 56 », bouton « Enregistrer les N truies faites » grisé sans truie cochée. Test une_case_par_jour_truies_porcelets_et_porcs.

Version Rust 2.119.0 : produitpharmacie gagne categorie (pharmacie, aliment, hygiene, autre), kg_par_sac, livraison_nom, livraison_depuis_id ; mouvementpharmacie.livraison_id. inventaire_tournant.rs : kg_du_nom (« (20) » dans le nom), sacs_livres (livraisons d'aliment reprises une fois en entrées de sacs), sacs_a_suivre, suivre + POST /stock/sacs/suivre ; icône de catégorie dans l'inventaire du jour. Pages Pharmacie (catégorie, kg par sac, regroupement) et Stocks (Produits en stock, Aliments livrés en sacs). departs.rs : modifier_depart + POST /departs/{id}/modifier (« ✏️ Modifier ce départ »). Tests poids_du_sac_lu_dans_le_nom, aliments_en_sac_suivis_et_comptes, modifier_un_depart_prevu.

Version Rust 2.118.0 : routes/mod.rs — POST /vente-directe/commandes/statut (commandes_statut_groupe, cases cmd_<id>, tout ou rien) ; logique du statut extraite dans appliquer_statut_commande (stock rendu/repris), aussi utilisée par commande_statut. vente_directe_commandes.html : case par commande, « Tout cocher » par partie, barre du bas (data-sans-alerte, confirmation pour Annulée). base.html : l'alerte de saisie ignore un formulaire data-sans-alerte. Test statut_change_pour_toutes_les_commandes_cochees ; essai Chromium sans tête.

Version Rust 2.117.1 : base.html (script « Saisie en cours ») — HTMLFormElement.prototype.submit enveloppé pour remettre eoSaisieEnCours à faux : les listes onchange="this.form.submit()" n'envoient pas d'événement submit et laissaient l'alerte beforeunload armée. Gestionnaire global de submit non modifié. Vérifié dans Chromium sans tête (avant : fenêtre ; après : aucune ; texte tapé puis lien : toujours prévenu).

Version Rust 2.117.0 : vente_directe.rs — table piececochonventedirecte (migration 0043), produitventedirecte.piece_id et poids_piece_kg ; estimation_vente additionne les kg commandés des produits d'une même pièce (produit à la pièce compté pour son poids) ; page rendements : tableau « Pièces du cochon » (ajout, nom vidé = suppression), choix de la pièce par produit. cameras.rs — un véhicule ou animal « déjà là » n'est oublié qu'après ANALYSES_AVANT_OUBLI (8) analyses de suite sans lui, ou 12 h sans être revu : le temps sans analyse (pas de mouvement) ne compte plus. Tests produits_d_une_meme_piece_additionnent_leurs_commandes, un_vehicule_gare_ne_fait_pas_de_nouvelle_photo.

Version Rust 2.116.0 : affectation.rs — repartir_cochettes() : pour chaque facture génétique « cochette » non verrouillée, les cochettes = truies entrées à ±20 j de la date, autant que facturées ; chacune paie dans la bande de sa première IA ; réformées sans IA écartées ; pas encore inséminées = part en attente. Appelée dans auto_assign_economic_invoices (db.rs). Coût génétique des bandes avec COALESCE(part, 1/n). Test cochettes_payees_par_la_bande_de_leur_premiere_ia.

Version Rust 2.115.0 : affectation.rs — présence par salle puis par site (porcelets nés sur place comptés après sevrage) dans present() et effectifs_sur_sites() ; parts_soupe() : sur le site de la machine à soupe (site_des_vannes, casesalle.num_vanne), part = soupe servie aux cases de chaque bande, de la livraison à la suivante du même stade (30 j max) ; mange_aliment() commun à cycle_present et parts_presence : croissance/finition mangés par toutes les bandes en engraissement sur le site à soupe, l’autre stade exclu seulement si son aliment est livré sur le site à ±15 j, finition au-delà de l’âge de départ ; consommation_jour() pèse les porcs selon l’âge. Tests aliment_soupe_reparti_selon_la_soupe_servie, porcs_nes_sur_le_site_comptes_apres_sevrage.

Version Rust 2.114.0 : routes/sortie_bande.rs — paramètre sortie_bande_sans_echo_jours (15 par défaut, 0–60, 0 = coupé) ; boucle horaire (main.rs) : truie non réformée de la bande, sans écho « pleine » ni mise-bas depuis sa dernière IA dans la bande, sort (bande_code=NULL) N jours après la première écho de la bande suivant cette IA ; entrée de journal « sortie_bande ». Réglage dans parametres.html (bloc modules). Tests non_pleines_sortent_15_jours_apres_l_echo et zero_jour_coupe_la_regle.

Version Rust 2.113.3 : economic_import — labeled_amount accepte des espaces en nombre quelconque entre libellé et montant ; parse_semence compte aussi « N DOSE IA » ; tests semence_yxia_total_ht_loin_du_libelle et semence_lbcia_total_ht_et_doses.

Version Rust 2.113.2 : inventaire_tournant — choisir/lignes_du_jour (plus ancien d’abord), encore() ajoute 1 produit (erreur si tous pris), renommer() : nom nettoyé, ≤120 car., refus doublon (casse ignorée), mise à jour produitpharmacie, mouvementpharmacie, traitementstock, code_produit, acteprotocole ; routes POST /stock/inventaire-tournant/encore et /stock/produit/{id}/renommer (journal). inventaire_jour.html — ✏️ renommer par ligne, bouton « ➕ Compter un autre produit ».

Version Rust 2.113.1 : plan_elevage — liste des appareils Zigbee = tous sauf compteurs (present=1) ; état : clés vibration, contact, occupancy, water_leak en booléens ; détecteurs de vibration posés : demarrages_24h et dernier_demarrage_s (zigbee_demarrage). plan_elevage.html — zigTexte affiche marche/arrêt, dernier démarrage, démarrages sur 24 h, contact, présence, fuite ; résumé court 📳/⏸.

Version Rust 2.113.0 : migration 0042 inventairetournant (date, produit, attendu, compté, fait le, par). routes::inventaire_tournant — option module_inventaire_tournant (coupée par défaut) et inventaire_tournant_par_jour (1 à 20) ; du_jour choisit les produits comptés il y a le plus longtemps (tournant ou mouvement inventaire), jamais comptés d’abord, choix gardé pour la journée ; POST /stock/inventaire-tournant/{id} remplace le stock et écrit l’écart en mouvement inventaire. inventaire_jour.html sur l’accueil (cockpit et classique) et la page Stocks ; case dans Paramètres → modules. Import truies : colonne Poids entrée → mesuretruie « Entrée élevage » à la date d’entrée. periode_mesure : listes Élevage/Verraterie/Gestante/Maternité + Entrée/Sortie (fiche truie, saisie rapide). Tests un_produit_par_jour_le_plus_ancien_d_abord, periode_choisie_dans_la_liste, poids dans le_numero_de_travail_se_personnalise_dans_l_apercu.

Version Rust 2.112.0 : migration 0041 partattente (facture, truie, part, bande figée) + colonne affectationfacturebande.attente. affectation::parts_presence — poids nul pour les bandes hors stade (âge à la date + 3 j via stage_bounds) dès qu’une bande cochée est au stade ; aliment truies compté par truies de la bande hors truies en attente ; controle_stade_aliment pour l’alerte ; repartir_aliment — truies sans bande présentes sur le site (factures gestante ≤ 30 j) en partattente, lignes attente=1 vers la bande où elles entrent ; rattacher_attente appelée par la page économique. economique.html — alerte ⚠, repère « au stade », ligne « truies hors bande (en attente de bande) ». Tests aliment_finition_seulement_aux_bandes_en_finition, truies_hors_bande_en_attente_puis_dans_leur_bande.

Version Rust 2.111.0 : migration 0040 acterealisetruie (acte, truie, date, événement). conduite::soins_a_faire — lignes « cochettes » : actes de cible cochette, date = date_entree + jour, cochettes présentes sans mise-bas ni acte fait, regroupées par acte et date ; soins::fait qui=cochettes — un événement traitement par cochette (1 dose, traitement_stock::appliquer) + acterealisetruie. base.html — script séparé « Import en cours » : voile et barre animée sur l’envoi d’un formulaire multipart dont l’action contient import, masqué sur eo:contenu-actualise, pageshow ou alerte ; imports.html l’appelle pour la photo. truies.html — colonne Race. Tests vaccin_des_cochettes_depuis_leur_entree ; banc Chromium (import réussi, erreur, autre envoi, sans fichier).

Version Rust 2.110.3 : affectation.rs — parts_presence() : pour un aliment truies sans mouvement de truies sur le site, compte les truies de la bande (bande_code) entrées et non réformées à la date, sur un site livré quand salle_id est connu ; repli sur charger_presence ensuite. Test aliment_truies_reparti_selon_les_truies_de_la_bande.

Version Rust 2.110.2 : affectation.rs — effectifs_sur_sites() (entrées/sorties par site et espèce) ; parts_presence() compte d’abord les animaux des sites livrés (truies ou porcs selon le stade), repli sur charger_presence ; repartir_aliment() appelé après un choix manuel de bandes et par refresh(). routes/mod.rs — page économique : bandes_site_ids (cycle_present sur les sites de la facture, aliment et véto) et parts_txt ; templates/economique.html : bandes hors site repliées dans « Autres bandes », pourcentages affichés. Import truies : aperçu avec date de naissance, âge en semaines, père, mère ; n° de travail num_travail_<ligne> modifiable, doublons refusés à la confirmation. Tests aliment_reparti_selon_les_porcs_du_site_livre, import_truies_numero_tests.

Version Rust 2.110.1 : routes/mod.rs — modifier_facture() commun + routes POST /economique/genetique|veto|semence/{id}/modifier (rédacteur + CSRF, montant obligatoire via economic_amount, journal) ; génétique : date, n° facture, fournisseur, désignation, nb_animaux, poids_total, montant_ht avec ht_manuel=1 ; véto : produit, quantité ; semence : désignation, nb_doses. Affectations aux bandes inchangées. templates/economique.html : formulaires <details> et ancres genetique-/semence-{id}. Test modifier_factures_tests.

Version Rust 2.110.0 : nouveau module bon_reproducteurs.rs — lire() reconnaît un bon (« reproducteur » + « tatouage ») et lit chaque ligne (tatouage, n° spécifique, race, naissance, père, mère, sexe ; mâles écartés), n° du bon, vendeur, date de livraison ; numero_travail = 6 derniers chiffres du n° national ; en_liste() produit le CSV de l’import truies. routes/mod.rs — pdf_analyser_bytes : pour un seul fichier, un bon reconnu part vers truies_analyser_bytes (aperçu puis confirmation) ; si le texte parle de reproducteurs sans ligne lisible, relecture economic_import::ocr_libre (tesseract --psm 3, le psm 6 des factures rend le tableau quadrillé illisible). Import truies : pere_national et mere_national repris. Tests lit_un_bon_scanne, une_facture_n_est_pas_un_bon, bon_reel (ignoré, EO_TEST_BON).

Version Rust 2.109.2 : routes/mod.rs — echos_de_la_bande() : dernière écho (echo/echographie, bande_id de la bande) de chaque truie non réformée de bande_code → pleines/vides/à revoir/sans écho ; page /bandes : si stade Gestation et au moins une écho, champs truies_pleines, truies_vides, truies_a_revoir, truies_sans_echo. templates/bandes.html affiche les pleines en gros, le détail en petit. Test echos_bande_tests.

Version Rust 2.109.1 : routes/mod.rs — inseminations_echographies : résultat douteuse (libellé « À revoir (rappel dans 48 h) ») → une tache type Rappel « Revoir l’écho : truie(s) N° », bande de la page (ou bande unique des truies en verraterie), échéance date de l’écho + 2 jours. Colonne Écho : « à revoir ». Test étendu.

Version Rust 2.109.0 : routes/mod.rs — inseminations_echographies (POST /inseminations/echographies) : une evenement 'echographie' par truie cochée non réformée, bande de la page (retour_bande) sinon bande actuelle de la truie (verraterie), case_id de la truie ; etat_inseminations ajoute t.echo (dernière écho echo/echographie de la bande, ou des 60 derniers jours en verraterie). templates/inseminations.html — choix « Échographie » (iaChoix : action, select résultat .ia-echo, champs IA cachés), colonne Écho. Menu : « Chaleurs, IA, échographies ». Test echo_inseminations_tests.

Version Rust 2.108.9 : templates/base.html — nouveau script séparé « Garder la position dans la page » : écouteur submit en capture (formulaires POST) qui note chemin + scrollY dans sessionStorage (eo-position-page), effacé sur eo:contenu-actualise ; au chargement, si même pathname, sans #ancre, moins de 60 s, on redescend (DOMContentLoaded + load). Le script global d'envoi n'est pas modifié. Testé dans Chromium sans écran (CDP) : repli 415 → même page garde la position (0 sans la correction), ajax inchangé, autre page et #ancre non touchées, rechargement simple en haut.

Version Rust 2.108.8 : routes/mod.rs — economique_aliment_modifier (POST /economique/aliment/{id}/modifier, rédacteur + CSRF) met à jour date, fournisseur, produit, silo, tonnage, montant_ht (economic_amount, négatif pour un avoir) et num_facture d'une livraisonaliment, sans toucher aux affectations de bandes ; retour sur #aliment-{id}. templates/economique.html — formulaire <details> « Modifier la saisie » sous le produit, visible seulement si session.peut_modifier. Tests modifier_aliment_tests et livraison_aliment_modifiable.

Version Rust 2.108.7 : routes/cameras.rs — sans_personnes_immobiles() : une place confirmée fixe (vue ≥ 5 min) est gardée 7 jours après la dernière vue (OUBLI_PERSONNE_FIXE_CONFIRMEE), une place non confirmée reste oubliée après 1 h. Ext Nord : l'objet revenu à 01:12 et 05:24 le 12/12 après plus d'une heure d'absence refaisait une photo.

Version Rust 2.108.6 : routes/cameras.rs — sans_personnes_immobiles() : une personne de score < 70 % restée à la même place (recouvrement > 0,7) plus de 5 min est retirée tant qu'elle ne bouge pas ; place oubliée après 1 h sans la revoir (Suivi.personnes_fixes). Ext Nord : 84 fausses personnes la nuit du 10 au 11/12 (scores 52–64 %). Simulation sur l'historique : 90 passages sur 419 retirés. Test une_personne_immobile_toute_la_nuit_est_ignoree.

Version Rust 2.108.5 : routes/soupe_pilotage.rs — cycles_du_jour() : un cycle est « fait » si effectue=1 OU si soupe_distribution a des vannes servies le même jour pour la même séquence et formule (le Mega-feeder laisse effectue=0 ; alerte soupe_repas fausse chaque matin à 06:30 du 03/12 au 10/12). Test repas_servi_sans_case_effectue_n_alerte_pas.

Version Rust 2.108.4 : routes/departs.rs — departs_passes() : départs annoncés confirmés (depart_prevu fait=1) + sorties de porcs sans destination notées « Départ du… » ou « Quai… », groupées par jour et bande ; une sortie dans les 2 jours avant un départ annoncé lui est rattachée (pas de double compte) ; chaque ligne porte la semaine ISO et les bandes (« B1.05 (27), B3.14 (35) »). Test derniers_departs_avec_quai_bande_et_semaine.

Version Rust 2.108.3 : routes/cameras.rs — Suivi.reflets : 3 taches retirées la nuit (sans_reflets_de_nuit) en 2 h sur une caméra véhicules → demander_nettoyage() crée la tâche « Nettoyer l’objectif de la caméra … (n° …) » type « Caméra » (une seule ouverte) ; farm_alerts affiche « Objectif de caméra à nettoyer » tant qu'elle est ouverte. routes/mod.rs — relier_bons_oublies_au_quai(), appelée au démarrage (db.rs, après les tables du quai) : bon d'apport sans aucun mouvement (ni transfert, ni quai_affectation, ni quai_sortie), non réforme, dont la bande a des porcs sur le quai dans les 10 jours avant le bon → synchronise_sortie_abattoir. Cause : apport 226121287812 du 25/11 importé le 02/12 comme réformes, remis en charcutiers par corriger_reformes_charcutiers (2.94.1) sans resynchroniser ; 35 porcs B3.14 et 27 porcs B1.05 restaient sur le quai.

Version Rust 2.108.2 : src/detection.rs — objets_et_nuit() (objets + image de nuit), image_de_nuit() (écart moyen des couleurs < 6/255), sans_reflets_de_nuit() retire la nuit les objets dont le haut touche le bord haut (y < 0,02). Appliqué dans cameras::surveiller aux caméras qui surveillent les véhicules (extérieures). Vérifié sur toutes les photos passées des caméras 4 et 5 : retire les 8 fausses du 08/12 (toile/insecte éclairé par l'infrarouge sur hangar-1), aucune vraie.

Version Rust 2.108.1 : src/routes/cameras.rs — Suivi.deja_la garde (Boite, Instant) ; retenir() met à jour les véhicules/animaux revus et oublie ceux non revus depuis OUBLI_DEJA_LA (10 min). Corrige les photos répétées d'un fourgon garé la nuit (score autour du seuil 0,5, perdu une analyse sur deux). templates/fiches_suivi_mise_bas.html : « Induction » devient « Déclenchée plus tôt ».

Version Rust 2.108.0 : src/routes/fiches_suivi.rs + templates/fiches_suivi_mise_bas.html — GET /bande/{id}/fiches-suivi-mise-bas (interdit au rôle engraisseur) : une page A4 par truie non réformée de la bande (bande_code ou événements de la bande). Pré-rempli : situation (série d'IA après la dernière mise-bas/sevrage, écho, entrée maternité IA+110, mise-bas prévue IA+115), moyennes NT/NV/MN/sevrés comparées à l'élevage, barres des portées précédentes, origine, 4 derniers lard dorsal, 3 derniers traitements. Cases à remplir : entrée maternité, mise-bas, adoptions, truie J1-J3, soins porcelets, sevrage, pertes J0-J28. Liens sur la page Bande (menu Actions) et la page Maternité.

Version Rust 2.107.0 : migrations/0039_visite_commande.sql (table visitecommande : vu_le, visiteur = empreinte sha256 IP+navigateur sur 16 caractères, source direct/e-mail/SMS, appareil, session_vente_id ; purge 400 jours). src/routes/vente_directe.rs — noter_visite appelée par GET /commande (robots, aperçus de liens, prefetch, ?ok/?err et rechargement < 30 min ignorés), resume_visites (accueil Vente directe, étape 3), page /vente-directe/visites (par jour sur 30 jours avec commandes, sources, appareils, 100 derniers passages). Liens des annonces marqués ?v=mail (e-mail) et ?v=sms (texte SMS proposé).

Version Rust 2.106.0 : src/routes/vente_directe.rs — annonce : case « SMS seulement » (sms_seuls=1 avec sms=1 : aucun e-mail, nb_attendu non vérifié ; sms_seuls sans sms refusé) ; texte SMS proposé terminé par « Stop SMS : dites-le-nous. ». Cas d’usage : 06/12/2026, 21 e-mails partis, 44 SMS refusés par Brevo faute de crédits SMS.

Version Rust 2.105.0 : src/routes/vente_directe.rs — annonce de l’ouverture des commandes : case « Envoyer aussi par SMS » (clients newsletter_sms=1, numéro mis au format 33…, une fois par numéro, nb_sms_attendu vérifié, envoi Brevo transactionalSMS, journal). src/routes/mod.rs — SQL_BANDE_TRUIE : bande de la fiche, sinon bande de l’IA/écho du cycle en cours (mise-bas, événements, parity::sow_band) ; page Truies : menu Bande « Choisir… » obligatoire, retrait explicite « aucune » (un menu laissé vide retirait les truies cochées de leur bande, 29 truies le 04/12/2026).

Version Rust 2.104.0 : src/offre.rs — EO_FORMULE=en-ligne (instances hébergées sur gestion.eo-elevage.fr) : module Mes équipements forcé à non, menus et pages ambiance/ventilation/Zigbee/IPX/caméras/machine à soupe remplacés par templates/formule_en_ligne.html, encart formule_encart.html à l’accueil, fonction de template formule_en_ligne(), outils MCP forcer_ventilation/arreter_forcage/regler_ambiance refusés et etat_salle sans ambiance, eo-regul ne démarre pas la régulation. Sans la variable, rien ne change.

Version Rust 2.103.0 : base.html — types de la saisie rapide dans un menu déroulant #fab-type-choix (options .fab-t data-type, plus de « Autres… ») ; type « adoption » : donneuse et receveuse (truies en maternité) postées sur /maternite/bande/0/adoption ; adoptions::transferer avec bande 0 convertit les numéros de truie en portée en allaitement (portee_courante) et prend la bande de la donneuse. Maternité : maternite_suivi::annoter met statut « reformee » (Réformée le jj/mm/aaaa, sans surveillance) quand truie.reformee=1 ; alerte « Mises-bas nécessitant un suivi » sans les truies réformées (NOT EXISTS, les mises-bas sans truie restent comptées).

Version Rust 2.102.0 : vente directe — table optionproduitventedirecte (migration 0038 : produit_id, nom, prix_kg, ordre), réglée par POST /vente-directe/produit/{id}/options ; prix par unité du produit (kg ou pièce) ajouté selon la quantité. Les lignes de commande gardent options_ids, options (noms) et supplement_options (colonnes ajoutées par db::init), donc retirer une option ne change pas les commandes passées. Supplément affiché dans la commande publique, la modification client, la confirmation, l’impression, la préparation et la modification côté éleveur.

Version Rust 2.101.0 : src/signal.rs — une fois par jour (premier envoi 2 min après le démarrage), POST JSON {id, version, systeme} vers https://eo-elevage.fr/eo-sevel/signal ; id = uuid v4 tiré une fois (parametre installation_id). Coupé par parametre signal_installation = 0 (Paramètres → Signal anonyme), EO_SIGNAL=0, et jamais en démo. Récepteur : /opt/eo-site/serveur/eo-site-signal.py sur CT 102 (127.0.0.1:8094, base /var/lib/eo-sevel-site/installations.db, pays et département lus dans les en-têtes Cloudflare, adresse IP jamais gardée). Page /installations (admin) : seulement si parametre installations_cle (≥ 32 caractères) existe, sinon introuvable ; lit /eo-sevel/signal/bilan avec l’en-tête X-Cle. Documents et exemples : numéros d’élevage, de facture, adresses et noms réels remplacés par des valeurs fictives ; adresse SOAP de la machine à soupe par défaut 127.0.0.1 (réglage soupe_soap_url). JOURNAL-AGENTS.md et COLLABORATION-AGENTS.md ne sont plus suivis par git.

Version Rust 2.100.1 : SOW_EXIT_REASONS et la saisie rapide (base.html) — motif « Morte à la mise-bas » après « Complication de mise-bas / hémorragie » (compté en mort par diagramme_resultat, qui cherche « mort »).

Version Rust 2.100.0 : src/tempo.rs — couleurs Tempo lues sur api-couleur-tempo.fr (today/tomorrow, codeJour 1/2/3), gardées en table tempo_jour, redemandées au plus tous les quarts d’heure tant qu’il en manque ; jour Tempo de 6 h à 6 h (jour_tempo). Plan : repère « tempo » (encart, calculé seulement s’il est posé), cadre gris les jours blancs, rouge les jours rouges. base.html : bouton Caméras entre Rapport et Imprimer si module_equipements.

Version Rust 2.99.0 : src/vehicules.rs — empreinte d’un véhicule (imagette 32×32 découpée par ffmpeg : 12 bacs de teinte décalés d’un demi-bac + 4 de gris, couleurs moyennes 4×4, centre et taille du cadre), distance (couleurs + disposition×2 + place), proposer = exemple le plus proche sous SEUIL 0,6 (+0,5 si autre caméra), visites (même type à moins de 20 min, « ignorer » exclu). Migration 0037_vehicule_vu (passage_id, indice, camera_id, empreinte, type, par ; déclencheur : la purge garde les exemples nommés). camera_passage.importee (photos déposées : hors passages et hors purge). Empreintes calculées à l’enregistrement d’un passage, sinon à l’affichage (60 par page). Page Passages : cadre « Véhicules du jour », menu de type par véhicule (POST /equipements/cameras/passage/{id}/vehicule/{indice}). Page /equipements/cameras/exemples : dépôt de 10 photos (ffmpeg → JPEG, détection, toute la photo si aucun véhicule), type d’un coup, compte des exemples. Essai #[ignore] essai_sur_les_vraies_photos (EO_VEHICULES_BASE, EO_VEHICULES_PHOTOS).

Version Rust 2.98.0 : alarmes coupées — migration 0036_alerte_sourdine (table alerte_sourdine(salle_id 0 = sans salle, type, libelle, jusqu_a UTC, par), déclencheur AFTER INSERT sur ambiance_alerte : alarme née acquittée tant qu’une coupure active vise sa salle et son type, pour tous les programmes). Routes POST /ambiance/alerte/{id}/couper (heures 24/48/72/168, acquitte aussi les ouvertes ; json=1 → réponse JSON) et /ambiance/sourdine/reactiver. Page Ambiance : bouton Couper, cadre « Alarmes coupées ». Plan : alertes de salle avec id/salle_id/coupee_jusqu_a, une alarme coupée ne clignote plus, panneau salle et capteur Zigbee avec Couper / Réactiver.

Version Rust 2.97.0 : affectation — bandes_pour_facture (règles communes import et refresh : aliment sans site ou stade inconnu → aucune ; cycle_present ; repli nearest_band), cycle_present vérifie le stade à date + JOURS_CONSOMMATION (3 j), stade « truies » (-gestation..sevrage), veto_stage(produit) (truies / sous_mere / ps / tous). achatveto.stade (TEXT NOT NULL DEFAULT 'tous', créée par economic_import::classer_rubriques_veto ; refresh l’utilise si la colonne existe). Aperçu d’import : propositions sur le site suggéré (ou l’unique site), menu « Pour qui » (stade_veto_N), champ caché propositions_ligne_N ; à la confirmation, bandes cochées identiques aux propositions → pas de verrou manuel, l’affectation reste automatique.

Version Rust 2.96.0 : routes/truie_recherche.rs — truie_par_saisie (numéro, n° national ou RFID entiers ; puis n° de vanne de la case, « v22 » accepté ; puis un bout du numéro, du n° national ou du RFID s’il ne désigne qu’une truie ; réformées après les présentes), utilisée par soins::enregistrer (qui = truie) et mcp::truie_par_numero(_toute). base.html — window.eoTruies (index /api/truies, désormais avec num_national ; filtrer : vanne exacte prioritaire) ; select[data-truie] reçoit un champ de recherche (options data-truie-id) ; input[data-filtre-truies] filtre les tr[data-truie-id] ; saisie rapide : recherche pour tous les types avec truie. Branché sur maternité (adoptions donneuse/receveuse, recherche de la liste avec RFID), transferts (déplacer des truies), IA par groupe, sevrage de bande, page Soins.

Version Rust 2.95.0 : caméras — colonne camera.coupure_plages (« 12345 08:30-20:00;67 10:00-12:00 », 1 = lundi), reprise de l’ancienne plage coupure_debut/coupure_fin pour tous les jours à la création ; Plage, plages_de, coupure_en_cours (une plage qui passe minuit appartient au jour où elle commence), jusqu’à 4 lignes dans le formulaire (coupure_N_debut/fin, coupure_N_jour_K). Factures vétérinaires — colonne achatveto.rubrique (veto, laboratoire, materiel), economic_import::rubrique_veto (mots-clés), classer_rubriques_veto à la création de la colonne ; choix par ligne à l’import (rubrique_ligne_N), en saisie manuelle et POST /economique/veto/{id}/rubrique ; la pharmacie (soins::PRODUITS) ne reprend que la rubrique veto ; Pilotage économique → Vétérinaire : totaux et tableaux par rubrique.

Version Rust 2.94.2 : base.html — entrée « Planning des départs » (/departs/planning) dans le menu Ma gestion, section charcutiers, sous Retours d’abattoir ; salles.html — bouton « 📈 Planning des départs » dans l’en-tête du cadre Départs prévus.

Version Rust 2.94.1 : départs — planning_departs : poids_a_viser (marge = poids × (prix + pénalité grille) − aliment cumulé, indice de consommation planning_ic 2,9 à 90 kg +1 %/kg, rendement 0,765 ; plage = marge à moins de 2 € de l’optimum) ; simulation porc par porc des chargements hebdomadaires (porcs ≥ bas de plage, erreur de tri planning_tri_kg ±6,5 kg) ; réglage planning_conso_kg_jour abandonné. Import économique : is_apport_reforme répond non dès qu’il y a des lignes de porcs (une ligne « Hors taxes réformes » classait à tort l’apport du 25/11) ; db::etablir_schema appelle economic_import::corriger_reformes_charcutiers (lots avec muscle ou plus-value technique remis hors réforme).

Version Rust 2.94.0 : départs — /departs/planning (routes/planning_departs.rs) : bandes actives de 110 à 300 jours avec porcs présents (band_stock_balance) ; poids carcasse estimé = repère des 6 dernières bandes terminées (poids moyen pondéré à l’âge moyen de départ) + gain (0,62 kg/j par défaut), ou depuis le dernier départ de la bande moins 0,6 écart ; loi normale (écart 9 kg) ; prix = cours porc_cooperl + plus-value moyenne des 5 derniers départs ; grille de pénalités relevée sur le bon Cooperl du 27/07/2026 (gamme 83–105 kg) ; aliment = prix finition livré sur 90 j × 2,7 kg/j ; meilleure semaine sur 8 = valeur d’un porc − aliment d’attente. Repères réglables (parametre planning_gain_kg_jour, planning_ecart_kg, planning_conso_kg_jour).

Version Rust 2.93.0 : machine à soupe — soupe_pilotage::boucle_interrogation (60 s, lecture seule, pas en démo) : GetSynoptique → soupe_megafeeder, ListeCycleEffectueGetList → soupe_cycle (jour en heure de Paris, heure_paris sans base de fuseaux) ; cycles_du_jour : repas attendu si fait (soupe_cycle ou soupe_distribution) dans les 7 jours, « en retard » 60 min après son heure ; alertes ambiance_alerte soupe_repas (une à la fois) et soupe_megafeeder (30 min sans réponse) envoyées par SMS ; cadre « Mega-feeder » et repas du jour sur /equipements/soupe.

Version Rust 2.92.3 : démo — demo_portal::soupe_fictive (refuse une base sans demo_portal=1) : 6 repas par jour (REPAS_SOUPE, horaires et vannes de l’élevage de l’auteur, poids fictifs), 60 jours de soupe_distribution et soupe_evenement (alarmes de débit acquittées de temps en temps), produits « X » fictifs, soupe_etat en direct selon l’heure ; n’ajoute que les repas terminés manquants, purge au-delà de 60 jours ; appelée à l’init et toutes les 20 s par main.rs.

Version Rust 2.92.2 : soins — soins::PRODUITS ajoute les produits de achatveto (sauf ECO-CONTRIBUTION, TRANSPORT, AVOIR) et retire les espaces en trop des noms ; le fer de l’élevage de l’auteur (PREVIRON 200MG/ML FL 100ML, acheté mais jamais créé en pharmacie) devient proposé.

Version Rust 2.92.1 : soins — PORTEES donne la vanne (casesalle.num_vanne de COALESCE(e.case_id,t.case_id)), liste rangée par vanne, libellé « Vanne N · P porcelets · bande » ; le soin « porcelets » accepte aussi le n° de vanne.

Version Rust 2.92.0 : soins — page /soins réorganisée (4 chiffres en tête, derniers soins regroupés par soins::regrouper : même jour/produit/motif/sorte d’animal, doses additionnées, numéros dépliables ; pharmacie en bas avec badge d’état et un seul formulaire « J’ai reçu / J’ai compté en tout ») ; onglet « 💉 Soin » dans la saisie rapide (base.html, POST /soins/enregistrer, listes par GET /api/soins/choix) ; qui = « porcelets » : numéro de truie (sa portée) ou code de bande (toutes ses portées sous la mère, portee_effectif.presents>0), un evenement traitement par portée sur la truie avec nb_doses = doses × porcelets et note « Porcelets : N × d dose(s) », soinportee du plan avec le même produit marqué fait.

Version Rust 2.91.0 : caméras — colonnes camera.coupure_debut/coupure_fin (« HH:MM », ajoutées par db::colonnes_detection_camera) : la boucle de détection saute la caméra pendant cette plage quotidienne (dans_coupure, passage de minuit géré) ; réglage parametre cameras_detection_pause=1 (POST /equipements/cameras/pause, bouton en tête de la page Caméras) coupe toutes les détections et SMS, relu toutes les 30 s ; tuiles « ⏸ COUPÉE ».

Version Rust 2.90.6 : caméras — jour_et_heure() donne « mer. 02/12/2026 » et « 11:41:47 » pour chaque passage, incrustés sur la photo (.cp-horodatage) et dans la légende de la page Passages et des vignettes ; quand_court() dit « aujourd’hui », « hier » ou « ven. 27/11 » ; le SMS de passage donne la date.

Version Rust 2.90.5 : démo — demo_portal::apparence_comme_un_eleveur (marqueur demo_apparence_v1) pose une fois accueil_style=cockpit, les critères de réforme et de cochettes et les seuils de l’élevage de l’auteur, et des places par salle à l'échelle de la démo ; un choix ultérieur du visiteur est gardé.

Version Rust 2.90.4 : démo — demo_portal::cases_et_animaux (marqueur demo_cases_v1) crée les cases des 13 salles et range truies (maternité une place chacune, verraterie et gestante par 25) et porcs (post-sevrage 28–77 j, puis engraissement ou prestataire) selon l'âge des bandes, par de vrais transferts datés ; supprime la salle vide « Maternité démo ». demo_portal::completer_vitrine (marqueur demo_vitrine_v1) ajoute lignées, verrats, IA/échos, soins, pertes, pesées, stock d'inventaire des bandes sevrées (porcs présents de la fiche bande), réformes, silos, compteurs eau/électricité (relevé quotidien 3 mois), entretiens, contrôles quotidiens. machine_soupe.html : plus d'erreur 500 sans trame reçue.

Version Rust 2.90.3 : démo — demo_portal::ambiance_fictive écrit toutes les 5 minutes (boucle de main.rs, et au démarrage) une température, une humidité et une ventilation fictives par salle dans ambiance_etat, selon le type de salle, avec mode « simulation » ; refuse toute base sans demo_portal=1.

Version Rust 2.90.2 : démo — demo_portal::plan_demo (marqueur demo_plan_v1) pose le plan des bâtiments prêté par Emmanuel (resources/demo-plan/plan.png, image entière, publication acceptée le 01/12/2026) dans plan_reglage et 15 repères (13 salles par leur nom, encarts Dernières opérations et À venir) aux positions de son élevage (REPERES_DEMO), seulement si la démo n'a pas déjà de plan.

Version Rust 2.90.1 : filtre euro avec milliers séparés par une espace fine insécable (milliers()), nouveau filtre euro0 (arrondi à l'euro) pour la case Marge partielle du tableau de bord ; case « Bandes configurées » : sans nombre_bandes, affiche les cycles ouverts et « conduite à configurer » au lieu de « None ». Démo : demo_portal::comme_un_elevage_equipe (marqueur demo_environnement_v1) active les modules équipements, machine à soupe, prestataires, charcutiers RFID, génétique, vente directe, type naisseur-engraisseur, modules d'équipement masqués comme chez l’auteur, nombre_bandes = bandes actives, et ajoute 13 salles d'un site complet (SALLES_DEMO). Tests montants_en_euros_avec_les_milliers_separes, la_demo_a_les_menus_et_les_salles_d_un_elevage_equipe.

Version Rust 2.90.0 : détection étendue. detection.rs : Genre (personne/vehicule/animal), CLASSES COCO retenues (personne ; vélo, voiture, moto, bus, camion ; oiseau, chat, chien, cheval, mouton, vache), classe la plus probable de chaque case gardée seulement si elle est dans la liste (un container « train » n'est pas repris en camion), NMS par famille, objets() remplace personnes(). Colonnes camera.detection_vehicules / detection_animaux et camera_passage.genres (db::colonne_genres_passage). Boucle : familles cochées par caméra ; photo si personne ou si véhicule/animal absent à la même place (recouvrement > 0,6) à l'analyse précédente (nouveautes, Suivi.deja_la non mis à jour pendant la pause de 30 s) ; SMS seulement pour une personne. Boîtes enregistrées avec genre et nom, résumé « 1 camion · 1 chien » (boites_et_resume, anciens passages = personnes). Pages : interrupteurs véhicules/animaux, badge VEILLE 👤 🚚 🐕, cadres de couleur étiquetés, filtre Quoi sur /equipements/cameras/passages (?genre=), cartes de passages sombres.

Version Rust 2.89.1 : page /equipements/cameras refaite en mur d'images (cameras.html, styles .cam-*) : compteurs (actives, hors ligne via PANNES, détection, passages du jour), une tuile 16/9 par caméra avec nom, salle, point d'état, « VEILLE PERSONNES », heure de l'image, passages du jour et dernier passage (quand_court), boutons Direct (2 s, arrêt quand la page est cachée), plein écran et ⚙ réglages repliés (interrupteurs actif / détection / SMS), « Tout en direct », bande des 6 derniers passages avec cadres, ajout et explications repliés.

Version Rust 2.89.0 : détection de personnes. src/detection.rs : modèle YOLOX-Nano (resources/modeles/yolox_nano.onnx, Apache-2.0, sha256 c789161e…, include_bytes!) exécuté par tract-onnx 0.23 (Rust pur), image mise en 416×416 BGR par ffmpeg (letterbox haut-gauche, gris 114, sans normalisation), décodage des cases 8/16/32, seuil objet×personne 0,5, NMS 0,45 ; ≈40 ms par image. routes::cameras::boucle (lancée dans main.rs) : caméras actif=1 AND detection=1 relues toutes les 30 s ; Reolink (Login par jeton en POST, GetMdState chaque seconde, Snap pendant un mouvement, analyse au plus toutes les 2 s), sinon image du flux RTSP toutes les 5 s ; photo gardée au plus toutes les 30 s par caméra dans <données>/cameras/AAAA-MM-JJ/HHMMSS-id.jpg (réduite à 1280 px) + ligne camera_passage (migration 0035, boîtes en fractions JSON) ; SMS Free optionnel (detection_sms, 10 min) ; purge horaire à 30 jours. Colonnes camera.detection/detection_sms (db::colonnes_detection_camera). Page /equipements/cameras/passages (jours, filtre caméra, cadres sur les photos, suppression), photo /equipements/cameras/passage/{id}/photo (chemin vérifié). Suppression d'une caméra = ses passages et photos. Tests : taille JPEG, décodage + NMS, modèle chargé sans personne sur image grise, hôte/chemins, page des passages.

Version Rust 2.88.3 : GET /diagramme-resultat/reference/modele.csv (diagramme_resultat::modele_reference) : CSV BOM + « ; » + virgule décimale, en-tête Case;Unité;Référence, une ligne par case (libellé, unité, valeur enregistrée dans arbre_reference) ; l'en-tête « Référence » est la colonne lue par l'import, le fichier rempli se réimporte tel quel. Bouton « ⬇ Télécharger le modèle de tableur » dans le bloc d'import. Test le_modele_rempli_se_reimporte (aller-retour des 24 cases).

Version Rust 2.88.2 : saisie rapide (base.html) : type « note » (bouton 📝 Note après Mise-bas) avec zone de texte #fab-note-texte (2000 caractères, dictée possible), sans truie ni observation ; parity::saisie_rapide branche "note" → INSERT tache(type='Note', echeance=date, titre=1re ligne coupée à 120 caractères, note=texte complet si plus long) ; visible dans tâches, tableau de bord, planning, semaine et calendrier jusqu’à « fait ». Test note_de_saisie_rapide_devient_une_tache.

Version Rust 2.88.1 : POST /diagramme-resultat/reference/moyennes (remplir_moyennes) : remplit seulement les cases de référence vides (ON CONFLICT … WHERE valeur IS NULL) avec les références techniques IFIP GT-Porc 2024 de l’orientation (clés ifip des CASES) et, en naisseur-engraisseur, la marge IFIP d’octobre 2026 (MARGE_IFIP = 1 771 €/truie/an, indicateur de marge mensuel publié le 09/11/2026) ; libellé posé seulement s’il n’y en a pas ; retour ?remplies=.

Version Rust 2.88.0 : nouveau module routes/tableur.rs (lecture .xlsx/.ods par zip + flate2, CSV/collage avec séparateur tabulation > point-virgule > virgule) ; POST /diagramme-resultat/reference/import (multipart, 11 Mo) : libellés reconnus par noms connus (NOMS, MOTS_EN_PLUS), colonne « Réf./Moyenne » prise si présente, seules les cases reconnues remplacées, retour ?importees= ; comparaison « cooperl » renommée « reference » (ancien lien accepté), plus aucun nom de marque sur la page ; style.css : à l’impression, fil d’Ariane, onglets de rubrique, barre du bas, toasts et alertes masqués sur toutes les pages.

Version Rust 2.87.0 : nouveau module routes/diagramme_resultat.rs (GET /diagramme-resultat, POST /diagramme-resultat/reference, section economique, menu Ma gestion → Résultats, profils avec truies). Arbre de 24 cases (marge sur coût alimentaire et renouvellement → produits / aliment / renouvellement → indicateurs techniques), calculé avec gte_periode (charger, charger_couts + variation de stock, tableau) et une requête EXTRAS_SQL (sevrés/portée, prix de vente €/kg carcasse et plus-value hors réformes, truies mortes, prix cochette et réforme). Comparaison au choix : période précédente de même longueur, références IFIP du livret, chiffres Cooperl saisis (table arbre_reference dans 0002, libellé dans parametre.arbre_reference_libelle). Écart coloré selon le sens de chaque case. Impression A4 paysage une page. Comparateur : bouton « Imprimer la comparaison » (A4 paysage, formulaires masqués). Tests : nombres_et_couleurs_des_ecarts, chaque_case_de_l_arbre_existe_une_seule_fois, calcul_sur_une_base_avec_ventes_et_achats, la_page_s_affiche_pour_les_trois_comparaisons.

Version Rust 2.86.3 : comparateur.html, champ « Chercher dans mes achats » (#cmp-cherche-achat) qui filtre les options du select #cmp-achat (tous les mots, sans accents), masque les groupes vides, affiche le nombre trouvé et sélectionne seul l'unique résultat.

Version Rust 2.86.2 : achats_factures lit quantités et montants avec CAST(... AS REAL) — achatsemence.nb_doses et achatgenetique.nb_animaux sont INTEGER et faisaient échouer le décodage en Option<f64> (erreur 500 sur /comparateur). Le test produits_des_factures_et_conversion_tonne_kilo couvre semence et génétique.

Version Rust 2.86.1 : comparateur relié aux factures — achats_factures (livraisonaliment en t, achatveto à la pièce, achatsemence à la dose, achatgenetique par animal ; lignes sans quantité ou montant ignorées), catalogue par produit et fournisseur (dernier prix, fourchette, nombre d'achats) avec recherche, POST /comparateur/depuis-facture (ouvre ou crée le comparatif du produit avec le dernier prix payé), POST /comparateur/{id}/depuis-facture (reprend un achat, ceux au nom proche d'abord). Conversion t → kg. Colonnes comparatif_offre.source et date_achat (ajoutées après 0002 dans db.rs). Test produits_des_factures_et_conversion_tonne_kilo.

Version Rust 2.86.0 : comparateur de prix /comparateur (src/routes/comparateur.rs, templates/comparateur.html, tables comparatif et comparatif_offre dans 0002_ventelot.sql, section d'accès economique, menu Achats). Offre : contenance d'une unité, nombre d'unités, prix pour 1 unité ou pour le lot → prix_total ; classement au prix par unité de mesure si toutes les offres ont une contenance, sinon au prix d'une unité ; écart en % au moins cher ; aperçu du calcul en direct dans le formulaire. Tests prix_ramenes_a_l_unite_et_au_kg et offres_classees_du_moins_cher_au_plus_cher.

Version Rust 2.85.3 : stade d'aliment « sous_mere » (valid_stage, stage_matches et stage_bounds de 0 au sevrage, répartition au prorata des truies) ; GTE : compté avec le post-sevrage ; tableau des bandes : compté dans l'aliment des porcs. Choix ajouté à l'import de facture et à la facture enregistrée. Test dans stades_et_sites_selon_le_cycle.

Version Rust 2.85.2 : band_stock_balance (stock − morts − vendus) ; remaining_band_pigs ne retire que les placements depuis le stock (case_source_id NULL, case_dest_id non NULL) ; total_band_pigs = bilan − sorties du quai sans bon (quai_sortie.vente_id NULL) — avant, unassigned + tous les transferts (B1.05 506/533 au lieu de 252, B2.12 951 au lieu de 288, B3.14 739 au lieu de 35). Fiche bande « Emplacement actuel » : porcs de la bande seulement (bandes_de_la_case), total de la case en plus si différent, cases sans porc de la bande masquées. Test un_deplacement_entre_cases_ne_compte_pas_de_porcs_en_plus.

Version Rust 2.85.1 : bandes_de_la_case(case, date) (entrées − sorties par bande, moins morts par bande_code, positives, la plus nombreuse d'abord) ; bande_de_la_case renvoie la plus nombreuse (repli : dernière arrivée) — avant, la dernière arrivée (second site Case 1 : 252 B1.05 + 28 B2.12 vue « B2.12 »). repartir_par_bande : salle entière et salle au quai donnent un mouvement par bande. Source « case:ID:BANDE » dans /transferts (option par bande pour une case mixte, aussi vers le quai via departs::sortie_quai_bande). Transferts : porcs = effectif réel (inventaire compris) hors maternité, bande_code = « B1.05 (252) + B2.12 (28) ». api_cases_porcs : bandes réelles. Test case_avec_deux_bandes_la_plus_nombreuse_d_abord.

Version Rust 2.85.0 : /transferts — la requête des cases ajoute bande_code (bande du dernier transfert de porcs entré dans la case), affiché dans les sources (case et salle entière), les destinations occupées et les lignes de salle entière. Nouvelle table quai_sortie (dans 0002_ventelot.sql) : sortie du quai sans bon d'apport (motif abattoir | vente_directe | autre), route POST /departs/quai/{id}/sortir (departs::quai_sortir). quai_en_attente déduit quai_affectation et quai_sortie, renvoie jours et en_retard (QUAI_JOURS_MAX = 7) ; alerte farm_alerts « Porcs sur le quai depuis plus de 7 jours ». synchronise_sortie_abattoir rattache les sorties « abattoir » sans vente_id de la bande (vente_id) au bon d'apport arrivé après coup, sans retrait des cases ; suppression du bon : vente_id remis à NULL (ventes.rs et resynchronisation). quai_annuler refuse un lot déjà sorti. Test sorties_du_quai_sans_bon_et_alerte.

Version Rust 2.84.2 : page /transferts — destination « Quai abattoir » (valeur case_dest_id=quai dans « Déplacer des porcs », source obligatoirement une case ; salle d'arrivée « quai » dans « Déplacer une salle entière », dest_{case}=quai). Les deux passent par departs::sortie_quai (transfert sans destination + quai_porc), contrôle de toutes les cases avant écriture pour la salle entière. apres_quai redirige vers /transferts?quai=N (+ reste/n si 1 à 9 porcs restent) ; bandeau avec le total en attente (departs::quai_en_attente). Test mettre_des_porcs_sur_le_quai_depuis_transferts.

Version Rust 2.84.1 : eo-regul — la bande en place et la consigne de courbe sont lues par lire_courbe (bande_de_la_salle : transfert, mise-bas, préconditionnement, erreurs propagées). En cas d'erreur, retenir_lecture reprend Memoire.derniere_lecture (dernier cycle réussi) au lieu de la consigne fixe, avec un avertissement « bande ou courbe illisible ». Origine : le 22/11 à 18 h 20, un cycle avait pris t_cible_fixe (24 °C) au lieu de la courbe (25,9 °C) et poussé PS1 de 32 à 82 %. Test une_lecture_ratee_garde_la_derniere_consigne.

Version Rust 2.84.0 : (1) Ordre des produits : POST /vente-directe/produit/{id}/deplacer accepte direction haut/bas/premier/dernier ou position (1 = en haut) et renumérote tout l'ordre (enregistrer_ordre_produits) ; POST /vente-directe/produits/ordre (ordre = ids séparés par des virgules, ids inconnus ignorés, oubliés remis à la fin) pour le glisser-déposer par la poignée ⠿ (pointer events, souris et doigt) sur /vente-directe#produits ; champ « Place dans la liste » dans Modifier. (2) Annonce : sessionventedirecte.annonce_sujet / annonce_message (texte gardé par vente, enregistré aussi à l'essai et à l'envoi ; bouton « Revenir au texte proposé ») ; POST /vente-directe/annonce/enregistrer ; POST /vente-directe/annonce/adresses (une adresse par ligne, « Nom <adresse> » accepté, une adresse invalide = rien n'est ajouté ; client existant → newsletter_email=1 et desinscrit_le effacé, sinon fiche client sans commande) ; POST /vente-directe/annonce/retirer/{id} (newsletter_email=0 + desinscrit_le). Tests : produit_deplace_a_la_place_choisie, adresses_saisies_a_la_main, annonce_ajout_d_adresses_et_texte_enregistre.


Version Rust 2.83.0 : nouveau module routes/vente_directe.rs. (1) Disponibilité : créer ou activer une vente (sans inventaire déclaré) remet produitventedirecte.quantite_disponible à NULL (sans limite) ; POST /vente-directe/inventaire-declarer (inventaire_<id> = quantité produite, reste = produit − commandé non annulé de la vente active, vide = sans limite) pose sessionventedirecte.inventaire_declare_le ; POST /vente-directe/tout-disponible l'annule. (2) Estimation : produitventedirecte.quantite_par_porc et reglageventedirecte.kg_par_porc (POST /vente-directe/rendements) ; cochons = max(commandé/rendement par morceau, kg total/kg_par_porc), arrondi au supérieur ; bloc « Vente en cours » en haut de /vente-directe. (3) Code de modification : le paramètre public_url valait l'adresse postale (« 12 LD LES PINS »), d'où un lien cassé dans le seul récapitulatif envoyé ; adresse_publique() n'accepte qu'une URL http(s), sinon l'hôte de la requête (X-Forwarded-*) ; Paramètres refuse une adresse non web ; RecapCommande.adresse ; e-mail refait (code en grand, date limite, livraison) ; confirmation indique si l'e-mail est parti ; POST /vente-directe/commande/{id}/renvoyer-code (refuse un lien local IP/localhost). public_url de la prod corrigé en l’adresse publique de l’élevage le 21/11 avec accord. (4) Annonce : GET /vente-directe/annonce, POST …/annonce/essai (à l'expéditeur) et …/annonce/envoyer (case confirmer + nb_attendu = destinataires affichés) ; destinataires = newsletter_email=1, plus option anciens clients ayant commandé ; clientventedirecte.desinscrit_le exclut ; lien de désinscription dans chaque e-mail ; sessionventedirecte.annonce_envoyee_le. Formulaire de commande : case « Prévenez-moi » (prevenir=1 → newsletter_email). (5) Pages client (commande, confirmation, modification) en cartes lisibles sur téléphone avec total en direct. En test, brevo_send n'appelle pas le réseau (envois gardés en thread_local). Tests : routes::vente_directe::tests (7).

Version Rust 2.82.1 : tableaux « Dates clés » des pages bande et truie regroupés dans templates/dates_cles.html (frise verticale, icône par étape, pastilles Fait / En cours / Prochaine / À venir, temps relatif, barre d'avancement de l'étape en cours). key_dates délègue à key_dates_au(date, calendrier, aujourd'hui) qui ajoute jours, prochaine, et pour l'étape en cours jour, duree, pct, suivante, fin. Tests dates_cles_donnent_avancement_et_rendu_vivant et dates_cles_apercu (ignoré, écrit EO_SORTIE).

Version Rust 2.82.0 : nouveau module routes/croissance.rs. Relevés d'une bande : pesee_bande, declarationmort.poids (par porc), sevrage evenement.poids_moyen, apports venteapport (carcasse → vif par rendement_carcasse_pct, défaut 76,5 ; lots_json par bande, réformes exclues). Avance en jours sur la courbe type gte_periode::poids_a_lage (inverse age_pour_poids), moyenne pondérée par source (pesée 1, vente 0,7, sevrage 0,5, mort 0,3 et ignorée sous 60 % de la courbe), √nombre et ancienneté (e^(−j/60)). Sans relevé : avance moyenne des apports de l'élevage sur 12 mois. Poids de départ : poids_cible de la bande, sinon poids vif moyen des apports de l'année (116 kg sur copie). Comparaison aux bandes habituelles (et non au calendrier J215 : premiers apports réels vers J185). Affiché : carte « Poids estimé de la bande » (/bande/{id}) et colonne « Poids estimé » du Planning. Vérifié sur copie : B2.12 porc mort 78 kg → ≈ 78 kg, départ ≈ 13/01/2027, 2 j de retard.

Version Rust 2.81.3 : /api/bande/{id}/cases renvoie pour chaque case « porcs » (porcs de la bande : transferts entrants − sortants de la bande dans la case − morts déclarés dans la case pour la bande, plafonné par l'effectif de la case), « porcs_case » et « presente ». Saisie rapide « Perte porc » : seules les cases présentes sont proposées, avec leur nombre de porcs (case unique choisie d'office) ; si aucune, toutes les cases restent proposées. Vérifié sur copie : B1.05 en 35Q2M Case 1 (252) partagée avec B2.12 (28) = 280. Essai ignoré cases_perte_sur_copie.

Version Rust 2.81.2 : (1) saisie rapide « Perte porc » : champ Poids (kg, facultatif, total si plusieurs porcs), contrôlé (> 0 et ≤ 50 000) et enregistré dans declarationmort.poids ; outil MCP declarer_mort : paramètre poids, repris dans la confirmation. Tests perte_porc_enregistre_le_poids et outil MCP. (2) Plan de l'élevage : listes « Appareil Zigbee » et compteurs limitées aux modules present=1 (les modules supprimés n'y figurent plus).

Version Rust 2.81.1 : audit OSV du Cargo.lock (18/11) — mises à jour compatibles : rustls 0.23.43→0.23.46, rustls-webpki 0.103.14→0.103.17, tokio 1.53.1→1.54.1, webpki-roots 1.0.9→1.0.12, zstd 0.13.3→0.13.5, zstd-safe 7.2.4→7.4.1, zstd-sys 2.0.16→2.1.3, quinn-proto 0.11.19, quinn-udp 0.5.16. Restent : rsa 0.9.10 (RUSTSEC-2023-0071, non compilé pour la cible), chrono (non maintenu, informatif), libsqlite3-sys 0.30.1 (RUSTSEC-2026-0459, local ; demande sqlx plus récent).

Version Rust 2.81.0 : /electricite et /eau refaites (templates/electricite.html) : bascule ⚡/💧, cartes compteurs avec puissance instantanée (zigbee_valeur), tuiles (consommation, comparaison ▲▼, moyenne par jour ou puissance moyenne, pic ou jour/mois le plus fort, sous-compteur, dernier relevé), graphiques avec échelle ronde (echelle_ronde/graduations), aire sous la courbe, repère « maintenant », barres en attente hachurées, bulle au survol/toucher, réglages repliés. Comparaison corrigée : limitée au dernier jour connu de la période (eau : dernier relevé, −48 % faux → −11 %), et pour l'électricité le dernier jour s'arrête à la même heure qu'aujourd'hui (journée en cours : hier à la même heure). Essai ignoré pages_electricite_et_eau_sur_copie.

Version Rust 2.80.0 : page Zigbee, menu « Renommer ou supprimer » par module. POST /ambiance/zigbee/renommer (nom 1–50 car., sans / # +, unique) : demande bridge/request/device/rename {from: ieee, to} déposée dans zigbee_commande (cible « bridge/request/device/… »), nom mis à jour tout de suite dans zigbee_appareil et dans les ipx_point rattachés. POST /ambiance/zigbee/supprimer : bridge/request/device/remove {id, force} (forcé si sur pile ou hors ligne), points ipx retirés, present=0. Pont : zigbee_pont::sujet_commande publie sur bridge/request/… ; les réponses bridge/response/device/* sont notées dans zigbee_commande.resultat et affichées en haut de la page (30 dernières minutes). Tests : renommer_puis_supprimer_un_module, les_demandes_au_pont_vont_sur_bridge_request.

Version Rust 2.79.1 : les pastilles 💉/💊 n'étaient construites que par le handler /planning. Déplacées dans accueil::ajouter_soins, appelé par frise_bandes (Planning, Places et flux) et enrichir (accueils cockpit et flux). Fenêtre « Fait » sortie dans templates/soins_pop.html, incluse par accueil_frise.html quand une bande a des soins ; le retour après Fait revient sur la page d'origine (?ok=soin, message affiché par le script).

Version Rust 2.79.0 : page Planning — (1) conduite::soins_planning : vaccins et traitements du plan sanitaire des truies (actes placés depuis l'IA, la mise-bas ou le sevrage) pour chaque bande active, plus les soins de portée non faits ; état Fait le / À venir / Aujourd'hui / En retard (≤ 21 j) / Non pointé ; un acte pointé plus de 21 j avant sa date prévue (et encore d'actualité) est signalé « à vérifier » (cas réel : Pigfen et Sebacil de B2.33 pointés le 27/09 pour fin novembre). (2) Tableau « Échéances, vaccins et soins » avec ces lignes. (3) Frise : pastilles 💉/💊 regroupées (écart < 3 %), rouge en retard, orange à vérifier, pâles si faites ; clic → fenêtre avec « ✓ Fait » (date, doses, POST /soins/fait avec retour=/planning?ok=soin) et « + » vers /soins. accueil::position_frise partagé. soins::fait accepte un retour. Tests : planning_montre_les_vaccins_et_soins, planning_sur_copie_reelle (ignoré).

Version Rust 2.78.0 : (1) cours.rs : blé meunier (EBM) et maïs (EMA) Euronext/MATIF, échéance la plus proche, relevés par live.euronext.com/fr/ajax/getPricesFutures toutes les 30 min en séance (10 h 45 – 18 h 45 en semaine) ; dernier cours, sinon compensation datée de la séance précédente ; échéance gardée en paramètre cours_echeance_<produit> ; les notes RNM hebdomadaires restent. Historique des relevés en graphiques SVG (jusqu'à 260 relevés). (2) Quotidien : l'historique paginé des notes devient un planning mensuel (?mois=AAAA-MM), liste du mois modifiable en dessous. (3) Travail de la semaine : le script était dans {% block title %} (« Tout cocher » inopérant, doublon en bas) ; la règle globale label{flex-direction:column} posait la case au-dessus du numéro ; truies en tuiles à toucher, compteur de cochées, barre d'action collante. (4) Imprimer refaite : cartes de choix, pastilles de colonnes, jeux tout prêts (Essentiel, Saillies, Maternité, Identité), tri et colonnes vides en pastilles ; mêmes noms de champs. (5) base.html : #onglets-section caché au-delà de 850 px (doublon du menu déroulant ; garde « { #… » à cause des commentaires Jinja {# #}).

Version Rust 2.77.0 : page Transferts, nouveau formulaire « Déplacer une salle entière » (POST /transferts/salle, champs dest_<case>/nb_<case>). Chaque case occupée de la salle de départ (hors maternité, qui passe par le sevrage) est proposée vers la case de même nom, sinon de même rang, de la salle d'arrivée, avec tout son effectif. Tout est contrôlé avant d'écrire (effectif de départ via case_departure_count, capacité d'arrivée cumulée, une case pouvant partir et recevoir), puis écrit dans une seule transaction ; chaque transfert garde la bande de sa case. Motif : le 23/09, 24 transferts de porcs saisis un par un depuis 23 cases ; le 11/11, 18. Test deplacer_une_salle_entiere.

Version Rust 2.76.14 : la saisie rapide pouvait monter plus haut que l'écran (hauteur maxi 100vh − 55px pour un panneau posé à 92px du bas) : avec « Autres… » ouvert, son en-tête et le bouton ✕ disparaissaient. Hauteur maxi ramenée à 100vh − 110px et en-tête collant (sticky) pendant le défilement.

Version Rust 2.76.13 : saisie rapide réordonnée d'après les saisies réelles des 60 derniers jours (IA 125, transferts 122, morts 75, pertes porcelets 53, sevrages 40, chaleurs 38, échos 30, mises-bas 18). Elle s'ouvre sur « IA / saillie » au lieu de « ELD / poids » ; ELD/poids, Sortie truie, Quai abattoir, Nouvelle cochette et Comportement (0 à 6 saisies en 60 jours) passent sous un bouton « Autres… », qui s'ouvre seul si l'un d'eux est choisi. Menu : le raccourci « Résultat économique » est retiré de « Bâtiments et mouvements » (la page reste dans Ma gestion > Économie).

Version Rust 2.76.12 : scripts/mettre-a-jour-zip.sh ne lance plus `cargo check` (inclus dans `cargo test`) ni `cargo clippy` (non bloquant, déjà lancé par la CI GitHub) : deux compilations complètes en moins à chaque mise à jour. Profil release sans `lto = "thin"` ni `codegen-units = 1`, qui saturaient la mémoire du serveur (pic 3 Go + 760 Mo de swap). Après une mise à jour réussie, seules les 10 dernières sauvegardes horodatées par le script sont gardées (base, binaire, unité systemd, static ; réglable par EO_GARDER_SAUVEGARDES) ; les sauvegardes faites à la main ne sont jamais effacées.

Version Rust 2.76.11 : la page RFID (2.76.10) avait un menu déroulant redondant avec le tableau affiché juste dessous. Reprise du design pour reprendre le motif déjà utilisé ailleurs dans l'app : chaque ligne du tableau porte directement son propre champ et son bouton « Enregistrer », sans liste déroulante séparée.

Version Rust 2.76.10 : nouvelle page « RFID » (menu Mes animaux) pour attribuer une boucle électronique à une truie, ou un identifiant RFID à une salle ou une case, sans passer par la fiche truie (qui ne permettait de la saisir qu'à la création) ni par la page Structure (qui risquait d'écraser les autres champs de la ligne). Les porcs d'engraissement et les porcelets sous la mère ne sont comptés que par effectif de case, donc aucune boucle individuelle ne peut leur être attribuée.

Version Rust 2.76.9 : sur la page Structure, les cases de post-sevrage et d'engraissement affichent maintenant le nombre de morts et la cause la plus fréquente, comme « Sevrés en moyenne » pour la maternité — demandé par Emmanuel pour repérer une case où l'on perd plus d'animaux que les autres. Calculé depuis declarationmort.case_id, toutes bandes confondues.

Version Rust 2.76.8 : sur la page Structure, les cases de maternité affichent maintenant « Sevrés en moyenne » (nombre moyen de porcelets sevrés et nombre de portées), comme la colonne « Réussite écho » pour la verraterie — demandé par Emmanuel pour repérer une case où l'on sèvre moins que les autres. Calculé à partir de la mise-bas (case figée à la saisie) et du sevrage suivant de la même truie (dans les 60 jours).

Version Rust 2.76.7 : le tableau « Ventilateurs déclarés » mettait tous les champs d'édition dans une seule cellule (colspan=9) avec une mise en page en ligne (flex-wrap) qui ne correspondait pas aux colonnes de l'en-tête — le bouton Supprimer retombait même sous la colonne Position quand ça ne tenait pas sur une ligne. Repéré par Emmanuel sur une capture d'écran. Chaque champ est maintenant dans sa propre cellule, alignée avec son en-tête ; les formulaires (modifier, supprimer) sont posés hors du tableau et les champs leur sont rattachés par l'attribut `form`, pour rester valides sans casser l'alignement.

Version Rust 2.76.6 : le tableau des cases de la page Structure affichait les mêmes colonnes pour toutes les salles (Porcs, Truies maternité, Porcelets sous mère/nourrice, Réussite écho), sans rapport avec leur type réel — demandé par Emmanuel après une capture d'écran de la Gestante. Colonnes maintenant choisies selon salle.type : engraissement/post-sevrage → Porcs ; verraterie/gestante → Truies + Réussite écho ; maternité → Truies + Porcelets sous mère/nourrice. RFID et Surface restent toujours affichés.

Version Rust 2.76.5 : les boutons de suggestion d'observation en saisie de chaleur (`.fab-chaleur-suggestions button`) ne fixaient pas de couleur de texte ; la règle générique `button{color:#fff}` s'appliquait par défaut sur un fond blanc, rendant le texte invisible. Couleur de texte ajoutée (vert foncé, comme les autres boutons de la fenêtre de saisie rapide). Repéré par Emmanuel sur une capture d'écran.

Version Rust 2.76.4 : la suppression d'une commande de vente directe échouait toujours (FOREIGN KEY constraint failed) : dans la base héritée, lignecommandeventedirecte et messageventedirecte référencent la commande sans suppression en cascade. effacer_commande efface d'abord les lignes et détache les messages (commande_id NULL) avant d'effacer la commande. Test effacer_commande_tests.

Version Rust 2.76.3 : l'enregistrement d'un message de vente directe (messageventedirecte) fournit cree_le, colonne obligatoire sans valeur par défaut héritée de l'ancienne base. Sans elle, chaque envoi Brevo (récapitulatif de commande, statut, test, campagne) échouait au moment d'être noté, et l'échec n'apparaissait nulle part ; aucun message n'était journalisé depuis le passage en Rust. Test journal_message_tests.

Version Rust 2.76.2 : une salle régulée n'est plus tenue à une seule source. Un chemin d'entrée (entree_t, entree_h, entree_lux) ou de sortie (sortie_ventil) peut porter son hôte en préfixe, « hote:chemin » (`<ip-automate>:api/core/ana/262197`, `zigbee:0x…/brightness`) ; sans préfixe, l'hôte de la salle (ipx_hote) s'applique comme avant. Résolution dans regul_core::hote_et_chemin (fonction pure, testée : sans préfixe, avec préfixe, hôte avec port, schéma refusé), utilisée par eo-regul (lire, ecrire, sortie_reelle, niveau_module, pause et renvoi selon l'hôte réel de la sortie) et par l'application (valeur_directe, lire_point, envoyer_commande, points.json, hôtes autorisés de l'Explorateur). Formulaire de la salle : les points sont saisis dans un champ libre avec liste de suggestions (les points d'un autre hôte sont proposés déjà préfixés), aide « hote:chemin ». Cas d'usage : Post-sevrage 1, sonde Zigbee muette, remplacée par une X-THL « [PS1] » sur l'IPX800 (262197-262199) tandis que le variateur reste en Zigbee.

Version Rust 2.76.1 : quand une action est refusée, l'assistant trouve la cause et corrige après accord (cas du 11/11 : « sèvre la Mater 2 » refusé, truie 500371 réformée avec portée ouverte à −2, pertes datées avant la mise-bas). routes::mcp : sevrer_salle refuse en nommant la truie et renvoie vers diagnostiquer_portees ; diagnostiquer_portees (salle ou truie, lecture seule) donne par portée nés totaux/vivants, morts-nés, adoptés, retirés, pertes, présents, et les anomalies avec l'outil de correction (truie réformée → cloturer_portee ; présents négatifs → corriger_mise_bas ; pertes avant la mise-bas → corriger_perte ; retirés au-delà des nés vivants + adoptés ; sevrage sans nb_sevres) ; cloturer_portee (évènement sevrage, nb_sevres 0 par défaut, note « Clôture (Claude) ») ; corriger_mise_bas (nés vivants/totaux, morts-nés, date, note obligatoire ajoutée à la mise-bas, présents avant/après) ; corriger_perte (date ou suppression, age_j recalculé) ; inventaire_case (inventairecase avec dernier_transfert_id = MAX(transfert.id), cree_par « Claude (connecteur) »). truie_par_numero_toute accepte les réformées. Test un_sevrage_refuse_se_diagnostique_et_se_corrige rejoue le cas complet (refus, diagnostic, corrections, sevrage, inventaire).

Version Rust 2.76.0 : le connecteur Claude (routes::mcp) fait ce qu'Emmanuel lui demande à la voix. Noms de salle abrégés reconnus partout (cle_salle / salle_par_nom : Engr2, eng 3, E2, PS1, Mater 1, verrat) ; transferer_porcs, declarer_mort, depart_porcs, cases_salle, deplacer_truie s'en servent, la case d'arrivée n'est demandée que si la salle en a plusieurs, les refus disent quoi corriger. Forçage minuté de la ventilation : migration 0034 (ambiance_salle.forcage_pct, forcage_fin UTC « AAAA-MM-JJ HH:MM:SS », forcage_retour), jouée une fois par db.rs via colonne_presente ; regul_core::forcage / forcage_en_cours / instant_utc / FORCAGE_MAX_MIN, Mode::Force ; eo-regul applique le forçage avant tout (salle vide comprise) et terminer_forcages efface les forçages échus au début de chaque cycle, en remettant le variateur Zigbee d'une salle non régulée à forcage_retour. Outils MCP forcer_ventilation (0-100 %, 120 min par défaut, 24 h au plus, refus si eo-regul ne bat plus ; salle non régulée = ligne ambiance_salle actif=0 créée avec la sortie du variateur rangé dans ipx_point et commande zigbee_commande immédiate), arreter_forcage, etat_salle (température, consigne, ventilation réelle, forçage, porcs par case, truies, bande, alertes), regler_ambiance (consigne fixe, plage, ventil min/max), que_sais_tu_faire. Page Ambiance : badge « Forcé à X % jusqu'à HH:MM » (ambiance::forcage_affiche). Tests dans mcp.rs sur base en mémoire (noms courts, transfert salle à salle, forçage puis levée, refus au-delà de 24 h) et regul_core.

Version Rust 2.75.4 : suites de l'audit du 11/11. main.rs ajoute le middleware entetes_securite (X-Frame-Options SAMEORIGIN, X-Content-Type-Options nosniff, Referrer-Policy same-origin). farm_alerts signale les sondes Zigbee muettes (disponible=0, vu_le non nul) et les piles sous 25 %. transferts_porcs redirige vers /transferts?reste=<case>&n=<N> quand il reste 1 à 9 porcs dans la case de départ ; la page affiche alors la question « que sont devenus ces porcs ? » (morts, déplacés aussi, inventaire, encore là) et présélectionne la case. Menu : Mes salles et Inventaire rejoignent « Bâtiments et mouvements », un seul groupe « Résultats », « Achats, stocks et consommations » ; 13 groupes → 8. Calculs protégés par `or 0` dans flux.html, commande_client_modifier.html, documents_obligatoires.html. Test un_petit_reste_apres_transfert_est_signale.

Version Rust 2.75.3 : les sessions de connexion sont conservées en base (table session_web, migration 0033, module routes::session_web). La DashMap reste le cache ; quand le cookie eo_session n'est plus en mémoire, auth::guard recharge la session depuis la base (utilisateur encore actif, nouveau jeton CSRF). Inactivité de 30 jours appliquée aussi en base, vu_le réécrit au plus une fois par minute ; déconnexion, changement de mot de passe, de droits ou désactivation du compte suppriment les lignes. Tests session_* dans session_web.rs.


Version Rust 2.75.2 : cameras.rs a un coupe-circuit en mémoire (PANNES, 60 s après un échec ffmpeg) ; pendant la pause /salles/camera/{id}/image répond 200 avec un SVG « Caméra hors ligne depuis HH:MM », un seul WARN par épisode de panne (ensuite debug), cameras.html affiche « hors ligne depuis HH:MM ». Test le_coupe_circuit_garde_la_premiere_heure_et_ne_previent_qu_une_fois.

Version Rust 2.75.1 : conduite::flux fournit jours_retard (jours après le départ prévu, 0 au plus tôt) ; flux.html ne fait plus de négation dans le template (« -s.jours_depart » donnait « invalid operation », erreur 500 dès qu'une bande encore pleine dépassait son départ). Test flux_supporte_une_bande_en_retard_de_depart.


Version Rust 2.75.0 : page /soins (routes/soins.rs) qui réunit le plan sanitaire à faire, la saisie d'un soin pour une truie, une bande, un verrat ou un porc, la pharmacie et l'historique. Chaque soin sort doses par jour × jours du stock (y compris un soin d'un seul jour) ; le stock peut devenir négatif. Onglet Soins sur la fiche truie, entrée de menu unique.

Version Rust 2.74.5 : sortie_reelle lit le niveau du module 0-10 V (entrée voisine de la consigne, nom « Voltage Level » vérifié), plus la seule consigne. Une commande non appliquée est renvoyée au plus une fois par minute (valeur voisine puis cible, le module ne réagissant qu'à un changement). Pause de 300 ms après chaque écriture IPX.

Version Rust 2.74.4 : SuiviSortie (regul_core) : alerte sortie_divergente ouverte après 180 s d'écart continu, fermée seulement après 900 s sans écart, pour ne plus clignoter à chaque relance. ambiance::boucle_regulation (serveur web) lit ambiance_heartbeat chaque minute : alerte critique regulation_arretee au-delà de 180 s de silence si une salle est pilotée.

Version Rust 2.74.3 : eo-regul lit courbe_id, hygro_cible, t_alerte_min, t_alerte_max et h_alerte_max en Option (un NULL valait 0 : fausse alerte « seuil 0 % » sur les salles sans seuil). Sortie relue à chaque cycle (sortie_reelle, Zigbee converti en %) : ambiance_etat et ambiance_mesure portent la valeur réelle, alerte sortie_divergente après 180 s d'écart de plus de 3 %. age_le_plus_ancien garde l'âge réel d'une sonde Zigbee. Alerte liaison fermée seulement si l'écriture a réussi. Textes vides d'adressage traités comme non renseignés.

Version Rust 2.74.2 : eo-regul lit ventil_min/ventil_max des points de courbe en Option<f64> (un NULL donnait 0 % le 31/10) ; écriture vers un variateur Zigbee (chemin …/brightness) convertie de % en 0–254.

Version Rust 2.74.1 : eo-regul, hors commande effective (simulation ou salle non pilotée), relit la sortie sortie_ventil de l'automate et enregistre cette valeur réelle dans ambiance_etat et ambiance_mesure ; le calcul non envoyé passe dans le message, affiché dans le panneau de salle du plan.

Version Rust 2.74.0 : repères plan_repere de type operations (OPERATIONS_SQL, plan_elevage.rs : transferts truies/porcs, départs, ventes, mises-bas, sevrages, IA, échos, soins, morts, regroupés par jour) et a_venir (conduite::a_venir : étapes de bandes non réalisées, soins de portée, départs prévus, tâches, entretiens sur 14 jours), calculés dans etat.json seulement s'ils sont posés.

Version Rust 2.73.3 : STADE_EFFECTIF (gte_periode.rs) range au post-sevrage l'aliment croissance « auto » livré dans un silo qui reçoit du 1er âge (ACTI, START, PREM') et jamais de finition, comme la GTE Cooperl (silo 09).

Version Rust 2.73.2 : outil MCP enregistrer_achat (semence, veto, génétique, aliment ; bande facultative ; mêmes tables que la saisie à la main de /economique, puis auto_assign_economic_invoices).

Version Rust 2.73.1 : outil MCP sevrer_salle (sevre toutes les portées ouvertes d'une maternité, porcelets répartis par portée entière dans une ou plusieurs cases de post-sevrage, truies vers la verraterie) ; cœur du sevrage de bande extrait en sevrage::sevrer, partagé avec la page ; bouton « Envoyer à l'IA » retiré des notes du plan (pilotage vocal par l'application Claude).

Version Rust 2.73.0 : repère « note » sur le plan de l'élevage (plan_repere.type=note, texte dans libelle, 4 000 caractères) ; POST /ambiance/plan/repere/{id}/texte ; panneau avec zone de texte et dictée (Web Speech API, fr-FR) quand le navigateur la propose. Demandes à l'IA : migration 0032 (demande_ia), routes::demandes_ia (/demandes-ia, réservé à l'admin), bouton « Envoyer à l'IA » et suivi dans le panneau de la note ; le programme serveur /usr/local/sbin/eo-demande-ia (minuterie eo-demande-ia.timer) confie chaque demande à Claude sur une branche demande-<id> (git worktree dans /opt/eo-sevel-demandes), puis la fusionne et met à jour quand l'admin clique sur Installer.

Version Rust 2.72.2 : délais d'attente des verrats dans l'alerte du tableau de bord et le rapport (UNION sur evenement.verrat_id, truie_id NULL) ; traitements des verrats nommés dans le rapport ; IA du verrat retrouvées aussi par le champ produit ; dates futures refusées côté serveur (verrats::date_passee).

Version Rust 2.72.1 : colonnes verrat.pere et verrat.mere (ensure_column), saisies sur /verrats (ajout, Modifier) et affichées sur la fiche verrat.

Version Rust 2.72.0 : /verrat/{id} (verrats::fiche) : soins et vaccins (evenement traitement avec verrat_id, truie_id NULL ; stock pharmacie via traitement_stock), actes de protocole (acterealiseverrat), IA faites avec le verrat, délai d'attente en cours. Liens depuis /verrats, la fiche de salle, le plan et la recherche.

Version Rust 2.71.2 : plan de l'élevage (cases[].verrats, 🐗 dans la case) et recherche (type Verrat, par numéro, race ou vanne).

Version Rust 2.71.1 : routes/verrats.rs (/verrats, menu Animaux, droit « truies ») ; colonnes verrat.case_id, statut, date_entree, date_sortie, motif_sortie (ensure_column) ; verrat affiché dans sa case (fiche de salle) et placé à sa case sur la feuille d'inventaire.
Version Rust 2.71.0 : routes/inventaire.rs (/inventaire, menu Ma gestion, droit « structure »), migration 0031 (inventaire, inventaire_ligne) ; feuille à une date donnée : truies/cochettes une par ligne (case actuelle), verrats actifs, portées sous la mère, porcs par case recalculés à la date ; quantités attendues figées à la création, trouvées et remarques saisies ensuite, écarts par ligne et par section ; impression A4 avec option sans les quantités attendues.

Version Rust 2.70.4 : economic_import::debut_pdf tolère jusqu’à 1 024 octets avant %PDF- (bordereaux reçus par messagerie) ; parse_synthese lit la ligne « Ensemble » et « Date Abattage » du bordereau de pesée Cooperl.

Version Rust 2.70.3 : la requête session_active de /commande ne renvoie date_livraison que si elle est aujourd’hui ou plus tard.

Version 2.70.2 — page Vente directe réorganisée (état de la vente, raccourcis, produits en liste repliable).

Version Rust 2.70.2 : templates/vente_directe.html réorganisé (bandeau .vd-etat, raccourcis, produits en <details class="vd-pli">), nb_nouvelles dans le contexte.

Version 2.70.1 — commandes clients en fiches par statut, alerte des nouvelles commandes.

Version Rust 2.70.1 : /vente-directe/commandes regroupe nouvelles / en cours / terminées (bouton d’étape suivante), et farm_alerts signale les commandes au statut « nouvelle ».

Version 2.70.0 — l’assistant Claude peut déclarer des morts, transférer des porcs et enregistrer des départs abattoir.

Version Rust 2.70.0 : trois outils d’écriture au connecteur Claude (src/routes/mcp.rs) : declarer_mort, transferer_porcs, depart_porcs, en deux temps (confirme), avec contrôle des salles/cases, de l’effectif, de la cause et de la date ; la maternité reste saisie dans EO_Sevel.

Version Rust 2.69.0 : src/cours.rs relève chaque jour (et à la demande, roue ↻) le prix de base Cooperl par /api/cours d’EO_Compare, le cadran de Plérin et la note hebdomadaire « Situation des cours et marchés » du RNM FranceAgriMer (blé FOB Rouen, orge rendu Rouen, maïs rendu Bordeaux) ; historique dans cours_releve (migration 0030).

Version Rust 2.68.2 : au passage en plein écran du plan, #fab et #fab-panel sont déplacés dans #plan-zone (comme le panneau de détail) et le + est forcé visible, y compris sur téléphone.

Version Rust 2.68.1 : /api/truies renvoie en_maternite ; perte porcelet = truies en maternité seulement, triées par vanne, n° de vanne exact prioritaire, choix automatique si une seule ; bouton + à gauche sur /ambiance/plan ; menu du compte : Administration avant Mes équipements et défilant ; mentions de Home Assistant retirées.

Version Rust 2.68.0 : « Mes résultats » fusionné en tête de Ma gestion ; rubrique directe « Plan » (.rust-menu-direct, sans bouton — le script du menu ignore désormais les rubriques sans bouton) ; Mes équipements devient un groupe du menu du compte (data-onglets="groupe" : onglets et fil d'Ariane limités au groupe).

Version Rust 2.67.12 : .rep.dim centré en « safe center » (sinon le débordement centré n'apparaît pas dans scrollWidth et le texte ne rétrécit pas), repères non étirés en var(--plan-fs) = largeur du plan/81 (6–14 px), panneau au-dessus de .nav-pouce sous 850 px.

Version Rust 2.67.11 : encart de salle (et sonde Zigbee visée par une alerte zigbee_*:ieee) clignote orange si ambiance_alerte gravite « alerte », rouge si « critique ».

Version Rust 2.67.10 : cases d'une salle à la même taille de texte (et résumées ensemble), plafond de police = largeur du plan/55, résumé court (data-resume=2 : température seule, vanne seule) sous 7 px, encart minimum 0,5 %.

Version Rust 2.67.9 : encart dimensionné dont le texte tomberait sous 9 px → affichage résumé (resume() côté page) ; repère zigbee d'un interrupteur avec ipx_point pilotable sur …/state → point_id, toucher = commander.

Version Rust 2.67.8 : plan_repere.w/h (encart en % du plan, texte ajusté), repère camera (vignette si dimensionné, image 5 s dans l'encart), GET /ambiance/plan/historique.json (ambiance_mesure /10 ou zigbee_mesure, ≤300 points, 1/7/30 j), zigbee_pont historise brightness (variateurs). Correctif : bloc panneau compteur inséré dans dessiner() en 2.67.7.

Version Rust 2.67.7 : salles hors régulation alimentées par les ipx_point zigbee de la salle (temperature/humidite/ventilation, brightness→%), mode "zigbee" ; toucher un repère relais bascule la lampe directement ; repère compteur (ieee dans libelle) : zigbee_valeur power + elec_jour 10 derniers jours. Ventil Ps-1/2/3 (TS0601) ne remontent pas leur vitesse.

Version Rust 2.67.6 : boutons − / + / ⤢ Ajuster et poignée ↘ sur le plan ; taille = part de la largeur disponible, localStorage eo-plan-taille (par appareil). setPointerCapture protégé par try (échouait sur événements simulés).

Version Rust 2.67.5 : bouton ⛶ Plein écran (Fullscreen API sur #plan-zone, panneau de détail déplacé dedans). Emmanuel ne veut pas que son plan soit découpé/recomposé : garder le dessin entier.

Version Rust 2.67.4 : plan sans cadre ni fond (fond du logiciel), zone sur toute la largeur de la fenêtre ; à l'envoi le navigateur coupe les bords transparents/blancs (canvas) et envoie crop_*/orig_* : plan_elevage::recadrer recale les repères (rotation comprise). Bouton « Retirer les marges » pour l'image déjà en place.

Version Rust 2.67.3 : repère case (ref_id=casesalle.id) : vanne, porcs (case_pig_count) ou truies + porcelets présents (portee_effectif non clôturée) ; POST /ambiance/plan/cases-salle pose toutes les cases d'une salle en grille.

Version Rust 2.67.2 : plan_reglage.rotation (quarts de tour, repères tournés (x,y)→(100−y,x)), plan ajusté à la hauteur de l'écran, onglets de rubrique masqués ; repères zigbee (ieee dans libelle, zigbee_valeur) et relais (ipx_point pilotable, ambiance::valeur_directe, commande via /ambiance/ipx/point/{id}/commander). ambiance::salles : configuree/ts lus en Option (un NULL de jointure donnait 0 °C) + champ a_mesure.

Version Rust 2.67.1 : le lien /ambiance/plan n'était que dans le menu téléphone ; ajouté sous Mes équipements et sur /equipements.

Version Rust 2.67.0 : routes::plan_elevage (/ambiance/plan) — image du plan (plan_reglage, 0015) et repères posés en % de l'image (plan_repere, migration 0029 : salle, température, hygrométrie, % ventil, mode, éclairage, texte). Mode travaux 🚧 : envoi du plan, ajout et glisser des repères. Clic sur un repère : consigne, plage, ventil mini/maxi (UPDATE partiel d'ambiance_salle) ou forçage 1 h d'un programme d'éclairage.

Version Rust 2.66.9 : maternite_suivi::truie_perte et parity (perte truie) renseignent perteporcelet.evenement_id (mise-bas de la truie dans les 40 j). Données 18/10 : 78 pertes orphelines (B2.12, B3.19, B1.25) rattachées, dont 3 saisies avant la mise-bas (500696, 500371).

Version Rust 2.66.8 : les 5 UPDATE de réforme/sortie (mod.rs, parity.rs ×3, import_historique.rs) remettent case_id et salle_id à NULL ; farm_alerts signale les truies dont la dernière IA a plus de 120 j sans mise-bas ni écho vide. Données 16/10 : historiques des truies 500711 (id 80, B3.40) et 0500711 (id 13, B2.33) séparés (import « Historique exporté en juillet 2026 » avait tout mis sur 500711), 2 doublons supprimés ; 500368 et 500371 sorties de leur case.

Version Rust 2.66.7 : VENTES_SQL exclut les apports lots_json "reforme":true (6 truies en 02 et 05/2026 comptées comme porcs vendus, poids et TMP) ; leur poids (REFORMES_SQL) reste dans les kilos produits de l’IC global.

Version Rust 2.66.6 : annulation de la 2.66.5 à la demande d’Emmanuel — les achats de cochettes restent sur les bandes affectées (cheptel de départ sur B1.52, B2.07, B3.14), pas d’amortissement sur la carrière.

Version Rust 2.66.4 : date('now')/julianday('now') SQLite passés en 'localtime' (entre 0 h et 2 h la date du jour était la veille ; préchauffage eo-regul 1 à 2 h en retard) ; Automatique : la fin de la plage horaire arrête la règle ; marge par bande : aliment avec affectationfacturebande.part, retenues plus soustraites (le « Total bon » Cooperl les inclut déjà en lignes négatives — vérifié sur l’apport 226081200001 : 103,89 + 99,85 = 203,74 €) ; graphique Économie, fiche bande et Productivité alignés.

Version Rust 2.66.3 : Revue — pages sans section rattachées (Automatique→ambiance, Départs→charcutiers, Rapport→productivité, Effectifs/Marquages→bandes), /assistant réservé admin/éleveur sans restriction, prestataire limité comme un salarié et sans /api (sauf causes de perte), sessions fermées après 30 j d’inactivité ; GTTT sevrés/truie/an = portées × sevrés par portée sevrée, taux de réforme sans les mortes par truie-année ; silos : rupture depuis aujourd’hui ; tableau des bandes : aliment PS+engraissement et IC sevrage→vente ; aliment des factures partagées et coûts eau/électricité répartis au prorata des animaux présents (colonne affectationfacturebande.part).

Version Rust 2.66.2 : Suivi maternité — une truie de la bande qui n’est pas dans une salle de maternité (ex. restée en gestante) n’est plus listée, sauf portée déjà sevrée.

Version Rust 2.66.1 : Suivi maternité — les truies réformées et les truies inséminées revenues vides ne sont plus listées ; une mise-bas prévue reprise de l’ancien logiciel (rien saisi) reste « À mettre bas ».

Version Rust 2.66.0 : Importer un document — bouton « Prendre la facture en photo » (appareil photo direct, photo redressée et réduite sur le téléphone, lecture par tesseract puis même analyse que les PDF).

Version Rust 2.65.4 : GTE — bouton « Tout réafficher » (vide le mémo localStorage des blocs/lignes masqués). Démo publique EO_DEMO_PUBLIC=1 (compte admin/demo affiché et pré-rempli, verrouillé, pages système consultables en lecture), Windows : dossier static livré et cherché à côté de l'exe.

Version Rust 2.65.3 : gte.html @media print — synthèse sur 1 page A4 paysage (en-tête élevage/période/référence, blocs en grille 2 colonnes, table-layout fixed, lignes sans valeur masquées via tr.gte-vide posé par comparatif.html, explications et flèches de tri masquées, pied de légende), détail par lot sur la page suivante ; nombres au format français dans les tableaux cmp.

Version Rust 2.65.2 : GTE — porcs et kg produits = vendus + variation du stock vif (morts_et_stock_kg renvoie morts, Δstock kg, Δstock têtes) ; produit animaux + Δstock valorisé au prix moyen de vente au kg vif ; indicateurs d'aliment « — » si plus de 75 j sans livraison (trou_de_saisies) — la règle « 75 j sans vente » est retirée (trou réel juillet 2025 → juin 2026). Données : 847 ventes 2025 reprises de mouvementstock code 46 dans venteapport (num_apport reprise-2025-*, poids vif × 0,765 ; sauvegarde elevage_avant_reprise_ventes_2025_20261013_095331.db).

Version Rust 2.65.1 : GTE — pertes PS/engraissement et stock vif incluent mouvementstock code_ifip 39/49 (morts antérieurs à fin juillet 2026, uniquement là). Données corrigées en prod le 13/10/2026 (sauvegarde elevage_avant_correction_stock_20261013_062020.db) : B1.52 lignes reprises 94 sevrés supprimée, entrée engr 664→284, stock 23/07 415→80, régul 339→12 ; B2.07 inventaire en double (168) et régul 169 (porcs vendus ensuite) supprimés.

Version Rust 2.65.0 : GTTT lu depuis les mises-bas/sevrages (evenement) au lieu de porteerang (B3.19, B1.25 manquaient), gestation calculée, ISSF / IDSR / taux de réforme ; GTE : stade d'aliment déduit du nom du produit quand « auto », IC global = aliment ÷ (kg vendus + kg morts + variation du stock en bâtiment, poids estimé par l'âge — gte_periode::morts_et_stock_kg, morts plafonnés à sevrés − vendus), indicateurs de ventes « — » si > 75 j sans apport ; templates/comparatif.html (colonne Évolution, période actuelle surlignée, vert/rouge). Test ignoré gte_gttt_sur_copie_de_la_base_reelle.

### Version 2.48.2 — Accueil sans bandeau d'alertes en double

Version Rust 2.64.10 : licence AGPL-3.0-or-later (LICENSE, Cargo.toml, /contact) ; scripts/mettre-a-jour-zip.sh mode EO_UPDATE_MODE=github (clone /opt/eo-sevel-build, branche master), clippy non bloquant, échec affiché dans /maj ; tests/navigation.rs : routes à paramètre et icônes de barre hors menu. Les versions 2.64.0 à 2.64.9 ont été déployées sans repasser ce test de synchronisation.

Version Rust 2.60.2 : maternite.html — data-indicateur="presents" remis sur la ligne (test historique_separe_cycles_et_affiche_presents_au_resume cassé par la 2.59.0).

Version Rust 2.63.1 : base.html site-brand = entete_nom (render() injecte NOM_ELEVAGE, static RwLock rechargé au démarrage et par parametres_maj ; défaut « EO_Sevel ») au lieu de « EI DUPONT JEAN » en dur ; Brevo : expéditeurs par défaut sans nom de personne ; aliment_previsions tonnage_90j|decimal1.

Version Rust 2.63.0 : renommer_bande (mod.rs) — champ code du formulaire rapide /bandes/{id}/modifier-rapide ; bande.code + 13 colonnes qui recopient le code (COPIES_CODE_BANDE : truie, porccharcutier, mouvementstock, saisieabattoir, tache, traitementcharcutier, porteerang.bande, achatgenetique, mouvementpharmacie, declarationmort, receptionachat, consoaliment_bande, pesee_bande) en une transaction ; doublon (insensible à la casse) et nom vide refusés ; n° de marquage recalculé avec le nouveau code.

Version Rust 2.62.0 : economique.html — JSON #eco-donnees (resultats_bandes + mensuel) ; JS : barres recettes/charges par bande (#eco-barres), cartes téléphone (#eco-cartes, tableau masqué < 700 px), pastilles prix/kg et coût/porc vs moyenne des bandes vendues (pas de référence IFIP économique en base), courbe SVG 12 mois (#eco-courbe), lots : frappe sans n° de semaine (regex ^[A-Z0-9]{3}\d{2}$) et TMP en couleur ; blocs secondaires en details.card.eco-pli. Test ignoré economique_sur_copie_de_la_base_reelle (EO_TEST_BASE).

Version Rust 2.61.0 : base.html — tables de plus de 14 lignes (tBodies[0]) repliées à 10 lignes par la classe eo-plie (CSS nth-child, compatible tri/formulaires/impression) + bouton ; exclusions : data-sans-pli (table mises-bas de maternite.html), ancre location.hash dans la table ; relancé sur eo:contenu-actualise.

Version Rust 2.60.3 : pharmacie.html mouvements dans <details class="card"> ; assistant.rs TABLES_INTERDITES + camera, COLONNES_INTERDITES (token_modification, token_desinscription) refusées dans la requête et masquées dans le résultat (SELECT *).

Version Rust 2.60.1 : synchroniser_protocole_portees ne crée des soinportee que pour les mises-bas de moins de 60 j sans sevrage ultérieur de la truie (avant : toutes les mises-bas, 162 lignes par acte).

Version Rust 2.60.0 : /sanitaire/plan (src/routes/vaccination.rs, sanitaire_plan.html) — frise éditable des actes acteprotocole par ligne cochettes (réf. arrivee) / truies (J0 = IA, réf. existantes conservées) / porcelets (réf. mise_bas → soinportee) / verrats (réf. annee) ; POST JSON dans un champ de formulaire, actes retirés → actif=0.

Version Rust 2.59.0 : /maternite vue mises-bas — modèle A choisi par Emmanuel : tableau (tr.mb-ligne#truie-ID) + panneau (div.mb-fiche#fiche-ID) ; mêmes formulaires et routes qu'avant (misebas, etat, perte), champs secondaires sous « Plus ».

Version Rust 2.58.8 : accueil_cockpit « À faire » — case = formulaire POST /taches/{id}/fait (retour=accueil → redirection /), auparavant case disabled décorative.

Version Rust 2.58.7 : economic_import::extract_pdf_text — si lopdf échoue au chargement ou ne trouve aucune page (PDF Cooperl LDPRX 4.54, apport 226101200003), lecture par `pdftotext -layout` (pdftotext_secours, dossier temporaire supprimé).

Version Rust 2.58.6 : formulaire disjoncteur liste les io 65552..65563 de chaque hôte (entrees_ipx) ; code n:hote|io crée le ipx_point (role disjoncteur, nom_entree) dans enregistrer.

Version Rust 2.58.5 : automatique_simple.html (questions numérotées, remplit c0_*/a0_* cachés ; champ mode=essai|vrai lu par enregistrer) pour modele=minuterie|disjoncteur ; libellés de automatique_regle.html réécrits (Quand… / Alors faire…).

Version Rust 2.58.4 : modèle « minuterie » dans MODELES (condition point = 1 pendant 30 min → action début valeur 0 sur la même sortie).

Version Rust 2.58.3 : macro onglets (ambiance_automate_onglets.html) liste les TYPES_V5 + Accès, titre Ipx800v5 ; GET /ambiance/automate, /ambiance/ipx, /ambiance/ipx/carte, /ambiance/ipx/explorateur redirigent vers /ambiance/ipx/v5/relais.

Version Rust 2.58.2 : onglets de l'automate sans Éclairage ni Automatique ; TYPES_V5 en blocs (BlocV5 plage ou motif) avec extensions X-THL (ana X-THL;XTHL + io ]Fault), X-010V (ana + io x-010v), X-PSU (io [XPSU]) ; macro automatique_onglets.html (Règles, Éclairage, Nouvelle règle) utilisée par automatique*.html et ambiance_eclairage*.html.

Version Rust 2.58.1 : /automatique/nouvelle propose des modèles (MODELES : lumière → /ambiance/eclairage/nouveau, alerte température, brumisation, chauffage, hygrométrie, porte la nuit, règle vide) ; /automatique liste aussi les programmes d'éclairage (eclairage_programme/eclairage_etat) ; une règle ne peut pas commander une lampe d'un programme d'éclairage actif (conflit avec eo-regul).

Version Rust 2.58.0 : module Automatique (routes/automatique.rs, migration 0028, /automatique) — règles si… alors… : conditions sur ipx_point (IPX et Zigbee via ambiance::lire_point), température/hygrométrie de salle (ambiance_etat, périmée après 15 min), phase soupe ; logique et/ou, délai, plage horaire ; actions commande (pilotable seulement, refus si ventilation en régulation, journal ipx_commande_journal utilisateur='automatique') et SMS, au début ou à la fin ; boucle 10 s lancée par main ; règles neuves en essai (journal seul) ; capteur muet = ni déclenchement ni fin. Test les_pages_se_rendent rend automatique*.html et ambiance_carte.html. 2.57.0 corrigée : filtre urlencode inconnu sur les pages IPX800 V5. /decouvrir redirige vers le site vitrine https://eo-elevage.fr/eo-sevel/.

Version Rust 2.57.0 : onglet « IPX800 V5 » de l'automate (/ambiance/ipx/v5/{relais,digitales,analogiques,opto,collecteurs}) — une page par type de la carte mère, plages d'identifiants fixes (TYPES_V5 dans routes/ambiance.rs), sans réglage de section ; ipx_carte et ipx_v5 partagent ambiance::carte ; champ « retour » des formulaires affecter/commander pour revenir sur la page V5.

Version Rust 2.56.1 : frise des bandes — nom du stade écrit dans chaque segment, segment en cours entouré (en_cours) ; /planning reprend la frise (accueil::frise_bandes) + tableau « Les bandes en détail » (stade, animaux, salles, prochaine étape, dates de chaque période).

Version Rust 2.56.0 : /eau (même page que /electricite, Genre::Eau) — conso d'eau par jour = écart entre relevés réparti par jour, vues semaine/mois/année, prix parametre eau_prix_m3 ; sous-compteurs électriques parametre elec_parent_<ieee> (barres empilées, « dont … »).

Version Rust 2.55.1 : table elec_heure (migration 0027) — historique horaire importé de Home Assistant (statistiques sensor.tri_energy / sensor.machine_a_soupe_energy, 08/03→25/09/2026, rattrapages après silence répartis, estime=1) ; vue Jour sans mesures → barres par heure importées.

Version Rust 2.55.0 : /electricite (src/routes/electricite.rs, section energie) — consommation par compteur Zigbee : jour (courbe ¼ h + kWh/heure), semaine, mois, année ; kWh = intégrale de total_power|power (trous > 10 min ignorés), validé contre les relevés d'index ; table elec_jour (migration 0026, sans purge) complétée toutes les 6 h et à l'ouverture ; prix parametre elec_prix_kwh.

Version Rust 2.54.2 : /energie — tableau des relevés de chaque compteur replié (details.en-releves, résumé : nombre, dernier relevé, conso).

Version Rust 2.54.1 : /rapport section « Machine à soupe » (rapport::soupe_incidents) : cycles Test circuit→Test circuit avec phase 37 ≥ 3 min, reçu par vanne = somme des passages (max par suite de relevés), consignes de la séquence/formule sur 7 j, manques > 2 kg et > 15 % ; alarmes courtes seulement comptées. Phase 37 renommée en base (48 événements).

Version Rust 2.54.0 : soupe phase 37 « Alarme débit distribution » → alerte critique soupe_distribution (SMS) après 180 s.

Version Rust 2.53.1 : carte Assistant Claude dans /equipements, réglages lisibles en thème sombre.

Version Rust 2.53.0 : connecteur Claude MCP (/mcp/{jeton}, src/routes/mcp.rs), page /assistant (src/assistant.rs, SQL lecture seule), ancienne dictée vocale supprimée.

Version Rust 2.52.5 : Proxmox — adresse http forcée en https (la redirection perdait le jeton) ; refus 403 sur /nodes/{n}/status affiché au lieu d'une page vide.

Version Rust 2.52.4 : « QR code » au lieu de « code QR » (page Découvrir).

Version Rust 2.52.3 : suppression de salle — bloquée seulement par cases, truies ou transferts ; contrôles/alertes/observations/IPX/caméras détachés (salle_id NULL, nom conservé), réglages et mesures d'ambiance supprimés.

Version Rust 2.52.2 : synchronise_sortie_abattoir — une case avec inventaire (daté avant l'apport) prend l'effectif compté (case_pig_count) au lieu de l'estimation par transferts. Données prod 05/10 : inventaire Case 1 du second site (id 1) dernier_transfert_id=146, apport 12 = 109 porcs de la case 47.

Version Rust 2.52.1 : téléphone — entrée « Salles » dans la barre du bas, groupe « Salles et ambiance » (.menu-tel, ignoré par le fil d'Ariane) dans le menu du compte : les menus du haut sont masqués sous 850 px.

Version Rust 2.52.0 : module Serveur Proxmox (/equipements/proxmox, src/proxmox.rs) : lecture seule par jeton PVEAuditor (parametre proxmox_url/jeton/secret), nœuds, VM/CT, stockages, sauvegardes vzdump ; boucle 5 min, SMS via Free SMS (proxmox_alertes, proxmox_suivis, proxmox_signales).

Version Rust 2.51.3 : /decouvrir alignée sur les rôles réels (salarié en consultation, conseillers via sections, prestataire) ; /contact public sans la note interne « Avant une ouverture publique ».

Version Rust 2.51.2 : /decouvrir enrichie (accueil, salles, automate, éclairage, soupe, GTE, résultats, vente directe, rôles, modules à la demande) ; bandeau vert plus fixe (section au lieu de header, sticky global).

Version Rust 2.51.1 : pied de page sans « Rust » ; page publique /decouvrir (présentation détaillée, maquettes qui se déplient au défilement), lien depuis la page de connexion.

Version Rust 2.51.0 : saisie rapide « Quai abattoir » — porcs sortis des salles mais encore à l'élevage jusqu'au bon d'apport (quai_porc/quai_affectation, repris en priorité par synchronise_sortie_abattoir) ; affichage /departs et Mes salles.

Version Rust 2.48.2 : accueils « cockpit » et « flux » : le bandeau rouge des alertes (accueil_alertes.html, supprimé) faisait doublon avec le bouton « ! » du menu (État de l’élevage) ; retiré. Bouton « Gérer les bandes » lisible : la règle `.rust-main a:not(…)` imposait sa couleur de lien au bouton plein (texte vert sur fond vert).

### Version 2.48.1 — Machine à soupe : sections repliables

Version Rust 2.48.1 : /equipements/soupe : « Repas des 7 derniers jours » et « Journal » deviennent des blocs `<details>` repliés par défaut ; la mise à jour en place (toutes les 10 s) conserve l'état ouvert/replié choisi.

### Version 2.48.0 — Frise des bandes agrandie et dans Places et flux

Version Rust 2.48.0 : accueil « cockpit » : la carte « Conduite des bandes » prend toute la largeur avec des lignes plus hautes (étiquettes 190 px, lignes 54 px) ; « Prochaines interventions » passe dans la rangée suivante. Places et flux (/flux) : même frise en tête de page (`accueil::frise_bandes`, mêmes vues de bande et segments que l'accueil, gabarit `accueil_frise.html`). Le libellé « AUJOURD’HUI » ne chevauche plus le nom du mois.

### Versions 2.41.1 à 2.47.5 — résumé

Version Rust 2.47.5 : ce fichier n'avait plus été mis à jour depuis 2.41.0. Le détail de chaque version de 2.41.1 à 2.47.5 (machine à soupe : pilotage et synoptique ; import de factures ; truies improductives ; pages d'accueil au choix ; plans d'alimentation ; redevance DanBred) est dans `git log` ; `templates/correctifs.html`, lui aussi arrêté à 2.39.3, a reçu une entrée récapitulative 2.47.5. `.github/workflows/rust.yml` (resté à 2.39.3) est resynchronisé. Les tests remis en état à cette occasion (schéma de test sans `inventairecase.dernier_transfert_id` ni `zigbee_demarrage_reglage`, assertions périmées) ne changent pas le comportement de l'application.

### Version 2.41.0 — Ventilation des salles vides

Version Rust 2.41.0 : réglage par salle « Ventilation salle vide (%) » (fiche salle → Ventilation et consignes, colonne `ambiance_salle.ventil_vide`, vide = désactivé). eo-regul : si réglé, qu'aucune truie ni aucun porc n'est compté dans la salle (comptage case par case comme l'application) et qu'aucune arrivée n'est préparée (préconditionnement), la ventilation est tenue à ce pourcentage (mode `vide`, `regul_core::salle_vide`), sans alerte de température/hygrométrie. Badge « salle vide · ventilation réduite » sur /ambiance, « (salle vide) » sur la fiche.

### Version 2.40.1 — Machine à soupe : données de synchronisation

Version Rust 2.40.1 : les réponses de synchronisation du PC (R fiches vannes, S plans, U horaires, V système, W relais, X produits, Y formules…) sont gardées dans `soupe_donnee` (dernière réponse par commande) ; la page affiche la date de dernière synchronisation, les noms de produits (X, 16 premiers champs) et le nom du produit en dosage. Bloc « En direct » en grille. Constat : Mega-feeder n'interroge l'état (`c0`) que quand sa fenêtre de supervision est ouverte.

### Version 2.40.0 — Machine à soupe (écoute seule) et menu Caméras

Version Rust 2.40.0 : module facultatif « Machine à soupe » (Paramètres → Modules, `module_machine_soupe`, désactivé par défaut). Mes équipements → Machine à soupe (/equipements/soupe) : phase en direct, poids cuve, séquence/formule, vanne/consigne/contrôle/débit, repas des 7 derniers jours (prévu = consigne par vanne, distribué = différence du cumul machine), détail vanne par vanne, journal (phases + actions faites sur le PC). Alertes SMS via ambiance_alerte : `soupe_alerte` (phase 7 « alerte dosage ») et `soupe_silence` (> 10 min sans trame). Réception : POST /api/soupe/trames (jeton `soupe_jeton`, chemin public), service d'écoute Python servi par /api/soupe/script (scripts/soupe-ecoute.py, usbmon sur l'hôte Proxmox, lecture seule, contrôle vérifié). Migration 0024. Décodage : src/soupe.rs. Menu Mes équipements : ajout des entrées Caméras et Machine à soupe.

### Version 2.39.3 — Fusion carte de bande (2.38.1)

Version Rust 2.39.3 : fusion de la branche cameras (2.38.1, carte de bande) avec 2.39.2, après un déploiement de 2.38.1 qui avait retiré 2.38–2.39.2.

### Version 2.39.2 — Production par bande

Version Rust 2.39.2 : tableau pleine largeur ; BandeCycle.morts_reelles (sans Régul inventaire ni Départ / terminé) pour le taux de pertes de référence.

### Version 2.39.1 — Effectif après inventaire

Version Rust 2.39.1 : inventairecase.dernier_transfert_id (MAX(transfert.id) à la saisie) ; case_pig_count_conn et les deux CTE comptent les transferts du même jour d'id supérieur ; transfert case→même case neutre. Les anciens inventaires (NULL) gardent l'ancienne règle.

### Version 2.39.0 — Impression et cases incohérentes

Version Rust 2.39.0 : impression de /inseminations (CSS print) ; cases_incoherentes() (mod.rs) partagée par l'alerte, /structure#cases-incoherentes, Mes salles et la fiche de salle (astérisque rouge).

### Version 2.38.1 — Carte de bande (accueil)

Version Rust 2.38.1 : tuile « Truies inséminées » (nombre + date de la 1re IA) en tête du flux ; l'écho affichée ne peut plus être antérieure à la 1re IA du cycle (une écho « vide » du cycle précédent s'affichait) ; « Truies → verraterie » remplacée par « Truies en verraterie » (truies de la bande logées dans une salle de verraterie, `flux.en_verraterie`) ; emplacements actuels triés par bâtiment puis ordre/nom de salle (Engraissement 1 → 5) au lieu de l'effectif.

### Version 2.38.0 — Caméras des salles

Version Rust 2.38.0 : Mes équipements → Caméras (/equipements/cameras, table `camera`, migration 0023) : nom, adresse RTSP, identifiant/mot de passe gardés sur le serveur (extraits de l'adresse s'ils y sont collés), salle rattachée. Image servie par /salles/camera/{id}/image : ffmpeg tire une image du flux seulement à la demande (une capture à la fois par caméra, resservie 2 s, délai 10 s, rien sur le disque, mot de passe masqué dans les erreurs). La fiche salle affiche l'image et un bouton « Direct » (rafraîchissement 2 s tant que l'onglet est visible). Nécessite le paquet `ffmpeg` sur le serveur.

### Version 2.37.2 — Saisie par groupe

Version Rust 2.37.2 : choix Insémination / Chaleur (radio saisie_type, JS change l'action du formulaire).

### Version 2.37.1 — Paramètres

Version Rust 2.37.1 : retrait du bloc de renvoi « Aliment » de /parametres.

### Version 2.37.0 — Note de rentabilité

Version Rust 2.37.0 : /inseminations?bande= affiche note_rentabilite (mod.rs) sur 20 par truie. Inclut le travail non commité déjà en ligne (tableau des inséminations par bande, module_equipements).

### Version 2.36.2 — Capacités du flux

Version Rust 2.36.2 : conduite::capacites lit d'abord reglage.capacite_* (édité dans Paramètres), parametre.places_* (figé, plus éditable) seulement en repli.

### Version 2.36.1 — Correctif page Aliment

Version Rust 2.36.1 : la section #alimentation de aliment_previsions.html avait été insérée dans le bloc title (invisible) ; déplacée dans le bloc content, test ajouté.

### Version 2.36.0 — Production prévue par bande

Version Rust 2.36.0 : /flux ajoute la colonne Gestantes (capacite_gestante, fenêtre écho → entrée maternité) et le tableau de production par bande (à vendre = porcs × (1 − pertes après sevrage restantes), pertes moyennes des bandes terminées, 5 % par défaut).

### Version 2.35.0 — Aliment regroupé

Plans d'alimentation et réglages `aliment_*` déplacés de /parametres vers /aliment-previsions (section admin #alimentation, routes /aliment-previsions/plan/*, /reglages/maj accepte retour=aliment). Anciennes routes /parametres/aliment/* conservées.

### Version 2.34.1 — Installation de cloudflared expliquée

Version Rust 2.35.0 : la page Accès à distance affiche les commandes d'installation de cloudflared (paquet .deb officiel, lien /usr/local/bin) avec bouton Copier.

### Version 2.34.0 — Accès à distance (tunnel Cloudflare)

Version Rust 2.34.0 : `src/tunnel.rs` — eo-sevel lance et surveille `/usr/local/bin/cloudflared tunnel --no-autoupdate run` (jeton par TUNNEL_TOKEN, `parametre.cf_token/cf_actif/cf_adresse`), relance avec délai croissant, journal gardé en mémoire ; page admin Mes équipements → Accès à distance (/equipements/acces-distance). Remplace l'add-on Cloudflared de Home Assistant.

### Version 2.33.0 — Travail de la semaine validable

Version Rust 2.33.0 : /conduite/semaine — étapes repliables avec pastille « N à faire / terminé », vraies cases à cocher, « Tout cocher », POST /conduite/semaine/valider : `fait` → `travail_fait` (migration 0021, exclu de `truies_etape`) + `acterealise` pour un vaccin/traitement ; `pleine`/`vide` → événement echo ; `annuler`. IA, sevrage, mises-bas : liens vers leurs saisies (un vrai événement est nécessaire).

### Version 2.32.0 — Heure des mesures, vitesse des ventilateurs

Version Rust 2.32.0 : le pont Zigbee (eo-regul) horodate avec `last_seen` de Zigbee2MQTT (option `advanced.last_seen: epoch` activée) — au redémarrage Z2M republiait l'état en cache (PS-3 muet depuis le 26/09 01:14 paraissait mesuré à 06:58). Fiche salle et Mes salles : « Dernière mesure à HH:MM » (date si > 24 h, rouge si > 1 h) ; capteurs de l'automate avec valeur et heure ; ventilateurs : vitesse, arrêt, heure (variateur Tuya TS0601 : pas de lecture sur demande, vitesse connue seulement quand elle change).

### Version 2.31.0 — Alertes SMS Free Mobile

Version Rust 2.31.0 : `src/sms_free.rs` (API « Notifications par SMS » de Free : smsapi.free-mobile.fr/sendmsg), boucle lancée par eo-sevel chaque minute : battement `parametre.sms_battement`, SMS au redémarrage si arrêt > 5 min (coupure du 26/09 22h28 → 27/09 ~9h sans alerte), SMS des nouvelles `ambiance_alerte` ouvertes (critiques ou toutes, `sms_free_niveau`) ; page Mes équipements → Free SMS (/equipements/sms, réglages admin, SMS de test, historique `sms_envoi`, migration 0020).

### Version 2.30.1 — Rubrique Vente directe

Version Rust 2.30.1 : le menu « Achats et ventes » de la 2.30.0 devient « Vente directe » (vente à la ferme seule, visible si module_vente_directe) ; Économie et imports reviennent dans Ma gestion.

### Version 2.30.0 — Prestataires : bandes confiées, inventaire, aliment, pesées

Version Rust 2.30.0 : module `src/routes/prestataire.rs` (portail /engraissement réécrit) ; migration 0019 (`prestataire_option.equarrissage_obligatoire`, historique `bande_prestataire`, `consoaliment_bande` livraison/relevé, `pesee_bande`, réglage `debut_pesees`=180) ; `declarationmort.num_equarrissage` exigé selon l'option du prestataire de la bande ; inventaire via `mouvementstock` (est_stock=1) ; calendrier des stades par bande depuis les réglages de conduite, GMQ et date estimée du poids cible ; bandes confiées depuis Utilisateurs et depuis la fiche bande (`confier_bande`, un seul prestataire à la fois).

### Version 2.29.0 — Calendrier : IA après sevrage, vaccins, lisibilité

Version Rust 2.29.0 : (1) étape « IA des truies sevrées » le lundi qui suit le sevrage (IA du lundi au mercredi chez Emmanuel), liste des truies sevrées sans IA depuis ; (2) vaccins et traitements des protocoles truies (`acteprotocole`, référence gestation = IA, mise-bas, sevrage) placés pour chaque bande, « fait le … » depuis `acterealise` ; `Etape` porte désormais des chaînes possédées et est complétée par `toutes_etapes` ; (3) étiquettes du calendrier lisibles (texte blanc forcé, plus grand). Après le sevrage les truies quittent la bande : les listes verraterie/IA sevrées les retrouvent par leur événement de sevrage.

—

### Version 2.28.0 — Calendrier de conduite : parcours des truies

Version Rust 2.28.0 : demande d’Emmanuel (« il manque les IA, passage verraterie… »). Trois étapes de plus dans `conduite::etapes` : contrôle des retours en chaleur (IA + 21 j), passage en gestante (IA + écho + 2 j ; truies écho pleine encore en verraterie), passage en verraterie au sevrage (truies sevrées encore en maternité). Le réalisé (IA faites, mises-bas, truies sevrées) s’affiche dans les cases du calendrier et la liste de la semaine.

—

### Version 2.27.0 — Supprimer une case occupée

Version Rust 2.27.0 : Structure → Supprimer une case même occupée ou avec un historique : on choisit la case qui reprend tout. Transferts, pertes, inventaires, réceptions, observations, nourrices, événements et truies sont rattachés à la case choisie, puis un inventaire de reprise daté du jour fixe l’effectif exact (porcs repris + présents), sans quoi les transferts rattachés fausseraient `case_pig_count`. Transaction unique.

—

### Version 2.26.4 — Saisie rapide « Perte porcelet »

Version Rust 2.26.4 : le bouton de saisie rapide « Perte porc et porcelet » (perte en maternité, sur une portée) devient « Perte porcelet » ; « Perte porc » (bande et case) inchangé.

—

### Version 2.26.3 — Mes salles rangées par stade

Version Rust 2.26.3 : Mes salles suit le parcours des animaux, avec un titre par stade : verraterie, gestante, maternité, post-sevrage, post-engraissement, engraissement, autres (`salles::stade`, type puis nom ; tri naturel des numéros).

—

### Version 2.26.2 — Bande suivie dans les transferts de case à case

Version Rust 2.26.2 : un transfert de porcs « case → case » était enregistré sans bande_id ; la salle d’arrivée affichait « aucune bande en place » (Post-Engraissement : 313 porcs de B2.12 ; PS 2 et PS 3 : B3.19). Corrigé à la saisie (`bande_de_la_case`), à l’affichage (Mes salles remonte la chaîne des transferts, mouvements trouvés aussi par les cases) et dans les données (réparation idempotente au démarrage dans `achever_init` : 5 transferts au 26/09).

—

### Version 2.26.1 — Champs imposés par une courbe grisés

Version Rust 2.26.1 : fiche de salle et EO_Awel — quand une courbe est choisie, consigne fixe et ventilation mini/maxi (que la courbe impose via `consigne_courbe`) passent grisés en lecture seule, mention « fixé par la courbe ». readOnly et non disabled : la valeur fixe reste envoyée et conservée.

—

### Version 2.26.0 — Surveillance électrique, ventilation et réglages dans la fiche de salle

Version Rust 2.26.0 : (1) Surveillance électrique (`/ambiance/zigbee/electricite`, migration 0018) : pour chaque compteur Zigbee, marche/arrêt au-dessus d'un seuil de puissance, périodes de marche (`zigbee_marche`), temps de marche et démarrages du jour, kWh depuis le relevé de 6 h, phases (V, A), courbe 24 h (puissance historisée toutes les 2 min), alertes coupure de phase / surpuissance / marche trop longue / arrêt trop long, calculées par eo-regul. (2) Fiche de salle : vitesse de ventilation réelle (sorties rôle ventilation : IPX lu en direct, Zigbee en base) et consigne calculée ; formulaire consigne fixe ou courbe, plage, ventilation mini/maxi, seuils d'alerte (`/salles/{id}/reglages`, upsert `ambiance_salle`). Les seuils de la salle s'appliquent aussi aux sondes Zigbee sans seuils propres. (3) Champs d'alerte qui débordaient des cartes Zigbee : corrigé.

—

### Version 2.25.1 — Bandeaux de couleur

Version Rust 2.25.1 : retour d’Emmanuel sur la 2.24.1 (« plus lisible mais moins sympa ») — bandeau dégradé remis volontairement sur les cartes, nom en blanc : Mes salles (une teinte par type de salle), Éclairage (ambre), Zigbee (vert ; rouge si l’appareil est muet).

—

### Version 2.25.0 — IPX800 et Zigbee dans Mes équipements

Version Rust 2.25.0 : demande d'Emmanuel — « chaque appareil sa section ». Menu Mes équipements : entrées Automate IPX800 (/ambiance/automate) et Réseau Zigbee (/ambiance/zigbee). Page /equipements : deux cartes avec l'état lu en base (adresse et nombre de points de l'IPX ; pont Zigbee connecté et nombre d'appareils). Le Zigbee n'est plus un onglet de l'automate.

—

### Version 2.24.1 — Noms de salles lisibles

Version Rust 2.24.1 : les cartes (Mes salles, Éclairage, Zigbee, Ajouter une lampe, étapes du formulaire) utilisaient `<header>`, que style.css peint en bandeau vert foncé avec texte blanc (règle globale de l'en-tête du site) : noms illisibles. Remplacé par `<div class="tete">`. Ne jamais utiliser `<header>` dans le contenu des pages.

— Dernière mise à jour de ce document : 25 septembre 2026.

### Version 2.24.0 — Zigbee

Version Rust 2.24.0 : le réseau Zigbee d'Emmanuel (SLZB-MR5U, 25 appareils) quitte Home Assistant pour Zigbee2MQTT + Mosquitto sur ce serveur (voir mémoire serveur). `eo-regul` embarque un pont MQTT (src/zigbee_pont.rs, crate rumqttc, EO_ZIGBEE_MQTT=hôte:port ou off) : appareils, dernières valeurs (écriture bornée), historique 90 j des grandeurs lentes, file de commandes `zigbee_commande`, alertes pile/muet/seuils de température (migration 0017). Onglet Automate → Zigbee (`/ambiance/zigbee`, src/routes/zigbee.rs) : appareils par type, valeurs, pile, signal ; rattacher à une salle crée des points `ipx_point` hote='zigbee', chemin '<ieee>/<grandeur>' — lus/commandés par le pont dans `lire`/`ecrire` du démon et `envoyer_commande` de l'application. Donc : sondes dans Mes salles (valeurs + frise 14 j si pas de sonde IPX), interrupteurs comme lampes des programmes d'éclairage, compteurs relevés chaque jour dans Eau et électricité.

### Version 2.23.0 — Mes salles

Version Rust 2.23.0 : Ma gestion → Mes salles (`/salles`, `/salles/{id}`, src/routes/salles.rs). Une carte par salle (bande en place et jour, truies, porcs/places, T/H/lux, lampes, alertes, lavage) et une fiche réunissant tout ce qui est relié à la salle : cases et animaux, ambiance et 14 jours d'historique, éclairage et programmes, dimensions et ventilateurs (renouvellement d'air), alertes, mortalités et observations 30 j, mouvements, préconditionnement, points de l'automate. Rien n'est saisi : chaque bloc se construit à partir des liens en base et disparaît s'il est vide (demande d'Emmanuel : « chaque chose qui se relie à la salle s'incrémente ou le contraire »). Accès : droit « structure ».

### Version 2.22.1 — Section actuelle dans la liste des truies

Version Rust 2.22.1 : colonne « Section » sur /truies — salle actuelle (celle de la case si la case est connue, sinon `truie.salle_id`) et nom de la case.

### Version 2.22.0 — Ajouter une lampe en trois clics

Version Rust 2.22.0 : retour d'Emmanuel — déclarer une lumière était incompréhensible (il avait enregistré « Ecl Verraterie » avec le chemin `[1].name` copié de l'explorateur). Nouvelle page `/ambiance/eclairage/lampe/nouvelle` : liste des sorties commandables lues sur l'automate, bouton Allumer/Éteindre pour reconnaître la bonne, nom + salle, Enregistrer ; carte « Mes lampes » sur la page Éclairage (essai, suppression, lampes mal configurées signalées). **Correctif** : les objets `api/core/io/…` se lisent par `on` et se commandent par `{"on": bool}` (application et eo-regul) ; avant, la lecture d'un relais rendait son `_id` et la commande envoyait `{"value": 1}`.

### Version 2.21.0 — Pages de l'automate réorganisées

Version Rust 2.21.0 : les pages IPX800 partagent une barre d'onglets (`ambiance_automate_onglets.html`) : Vue d'ensemble (nouvelle, `/ambiance/automate`, src/routes/automate.rs — état de l'accès et de la régulation, compteurs, étapes de mise en route, dernières commandes, sans lecture en direct), Entrées et sorties (`/ambiance/ipx`), Carte, Éclairage, Explorateur (`/ambiance/ipx/explorateur`) et Accès (`/ambiance/ipx/acces`). L'ancienne page unique `/ambiance/ipx` est découpée par le paramètre `vue` ; « Ajouter » dans l'explorateur ouvre le formulaire d'ajout prérempli. Les adresses existantes restent valables.

### Version 2.20.0 — Programmes d'éclairage

Version Rust 2.20.0 : page `/ambiance/eclairage` (src/routes/eclairage.rs, migration 0016_eclairage.sql). Programmes combinant plages horaires, seuils de luminosité avec hystérésis et délai, minuterie d'extinction ; forçage temporaire, mode essai par programme, pause, duplication, journal (ipx_commande_journal). Décision dans `src/eclairage_core.rs`, pure et testée, compilée dans l'application et dans `eo-regul`, qui l'applique à chaque cycle (passe bornée à 20 s). Le programme agit sur fronts : un geste manuel n'est pas contredit avant le prochain changement. État par sortie dans `eclairage_etat`. Au 24/09, aucun relais d'éclairage n'est encore déclaré pilotable sur l'IPX : à faire depuis la carte de l'automate avant le premier programme.

### Version 2.19.2 — IA toujours rattachées à la bande

Version Rust 2.19.2 : une IA (ou chaleur) saisie sur une truie sans bande — cas normal juste après le sevrage — est rattachée à la bande active dont l'IA prévue tombe à 10 jours près (`bande_pour_ia`). Quand une truie est affectée à une bande (fiche truie, affectation groupée, déplacement depuis la fiche bande), ses IA, chaleurs et échos du cycle en cours restés sans bande y sont rattachés (`rattacher_cycle_a_la_bande`). Données corrigées le 23/09 : 64 IA/chaleurs de B2.33 (30 truies) rattachées ; la bande affichait « 1/1 IA, 100 % » au lieu de 30 IA, 19 pleines (63 %).

### Version 2.19.1 — Saisie rapide « Perte porc » avec case

Version Rust 2.19.1 : le bouton de saisie rapide « Perte porc après maternité » devient « Perte porc » et propose une case facultative (cases de la bande d'abord, via `/api/bande/{id}/cases`, puis les autres). La case est enregistrée dans `declarationmort.case_id` (effectif de la case décompté) et le stade est déduit de la salle.

### Version 2.19.0 — Truie vide, bandes avec truies / sevrées

Version Rust 2.19.0 : bouton « Truie vide : annuler la mise-bas » (maternité, onglet Sevrage, et page de sevrage) sur les mises-bas à 0 né : `POST /bande/{id}/mise-bas/{mise_bas_id}/vide` supprime la mise-bas et ses soins non faits, sort la truie de la bande et journalise ; refusé s'il y a des porcelets, pertes, adoptions ou un sevrage. Page Bandes séparée en « Bandes avec truies » (gestation, maternité) et « Bandes sevrées » (au moins un sevrage et plus aucune portée en cours).

### Version 2.18.4 — Adoptions constatées au sevrage

Version Rust 2.18.4 : sur la page de sevrage, une truie peut avoir plus de sevrés que de présents. Les porcelets en plus sont enregistrés comme adoptions (`adoptionporcelet`, « Adoption constatée au sevrage ») depuis les truies cochées qui en ont en moins, les plus gros écarts d'abord ; ce qui manque encore part en perte avec la cause choisie ; un surplus net de la bande est refusé, sauf choix « Nés vifs sous-estimés » qui corrige la mise-bas. Le tout dans la même transaction que le sevrage.

### Version 2.18.3 — Connexion rétablie

Version Rust 2.18.3 : retour du renvoi classique des formulaires quand la réponse du fetch n'est pas du HTML. Le script global envoie `FormData` (multipart) et les routes `Form` répondent 415 : ce 415 était jusqu'ici silencieusement suivi d'un envoi classique. La 2.18.2 le transformait en erreur affichée, ce qui bloquait tous les formulaires dont la connexion (retirée au bout de quelques minutes, retour en 2.18.1). À faire proprement, avec essai en navigateur : envoyer en `application/x-www-form-urlencoded` hors formulaires de fichiers.

### Version 2.18.2 — Plus aucune saisie perdue sur une erreur

Version Rust 2.18.2 : une erreur d'enregistrement reste affichée sur la page (même si la réponse n'est pas du HTML) ; alerte du navigateur avant de quitter une page dont un formulaire a été modifié sans être enregistré ; la page d'erreur propose « Revenir à ma saisie ». Fiche bande, saisie groupée : une ligne « Sevrés » remplie coche la truie, contrôle avant envoi, et l'action Sevrage renvoie vers `/bande/{id}/sevrage` avec les chiffres saisis préremplis (l'ancien sevrage groupé n'effectuait ni contrôle d'effectif ni sortie de bande).

### Version 2.18.1 — Plans d'alimentation lisibles

Version Rust 2.18.1 : Paramètres → Plans d'alimentation (`src/routes/plans_aliment.rs`) : une carte par catégorie (libellé clair, jour 0 de référence), triée par jour de début, frise des jours (transitions superposées, fin de période attendue d'après la conduite), alerte sur chaque période sans aliment prévu, modification repliée ligne par ligne, ajout avec catégories proposées. Mêmes formulaires et routes qu'avant.

### Version 2.18.0 — Page de sevrage par bande

Version Rust 2.18.0 (`src/routes/sevrage.rs`). `/bande/{id}/sevrage` : une ligne par portée non sevrée (nés vifs, adoptions, pertes déclarées, présents), nombre compté au sevrage prérempli, poids moyen facultatif. Un nombre inférieur aux présents enregistre l'écart en perte (cause choisie) avant le sevrage, dans la même transaction ; supérieur, il est refusé (adoption à saisir). Porcelets vers une case de post-sevrage (facultatif, capacité contrôlée) ; une fois le sevrage confirmé, les truies sortent de la bande (file « Prochaine IA ») et peuvent être déplacées vers une salle (verraterie proposée). Liens depuis la fiche bande, la liste de travail de la semaine et le Rapport.

### Version 2.17.0 — Conduite en bandes : calendrier, places et flux, analyse

Version Rust 2.17.0 (`src/routes/conduite.rs`). `/conduite` : calendrier des bandes semaine par semaine (IA, échos, entrée maternité, mises-bas, sevrages, transferts, départs), charge de travail pondérée par le nombre d'animaux avec semaines calmes / chargées / pics, occupation prévue maternité / post-sevrage / engraissement contre les places réglées. `/conduite/semaine` : liste de travail imprimable, truie par truie, plus soins de portée, protocoles, tâches et entretiens. `/flux` : occupation prévue sur 20 semaines, places de post-sevrage au jour de chaque sevrage, sorties d'engraissement (sevrés − morts − vendus), occupation actuelle par salle. `/analyse-bandes` : comparaison des bandes 1/2/3 sur leurs cycles, impact de la bande la plus faible sur l'année, truies qui tirent une bande vers le bas (petite portée, mort-nés, pertes, retours, faiblesse répétée), homogénéité des lots (étalement des mises-bas, poids de sevrage et de carcasse, étalement des départs). Alertes à 10 jours des étapes et des débordements de places dans la cloche d'alertes et le Rapport. Prévisions : taux de mise-bas et sevrés par portée tirés de l'historique de l'élevage. Places : `parametre.places_*` puis `reglage.capacite_*`.

### Version 2.16.0 — Rapport températures et actions 48 h, régulation

Version Rust 2.16.0 : nouvelle page `/rapport` (bouton « Rapport » du menu), bilan complet de l'élevage sur 7/14/30 jours : synthèse chiffrée, bandes, reproduction, maternité, mortalité (sans double compte des pertes de maternité), sanitaire et délais d'attente, stocks, ventes, eau/électricité, actions à mener dans les 48 h (étapes des bandes, rappels sanitaires, soins de portée, tâches, entretiens, alertes d'ambiance ouvertes, sondes ou régulation muettes) et récapitulatif des températures par salle (actuel, consigne, moyenne/min/max 24 h et 7 j, écart à la consigne, part des relevés hors seuils, alertes). Imprimable / PDF depuis le navigateur ; l'ancienne adresse `/rapport-hebdomadaire.pdf` y renvoie. `eo-regul` ne lève plus l'alerte « ventilation inefficace » quand sa commande n'est pas envoyée (simulation ou salle observée) : c'était la source des fausses alertes critiques. Saisie rapide « Perte porc après maternité » (bande seule) reprise de la version du 21/09. Feuille de style : celle déployée le 21/09 (navigation compacte recentrée, thèmes) plus la console des équipements 2.15.

### Version 2.15.5 — GTTT imprimable sur trois périodes

Version Rust 2.15.5 : `/gttt` reprend la présentation du GTE (bouton Imprimer, A4 paysage, en-tête avec le nom de l'élevage, trois périodes consécutives côte à côte). Les indicateurs ISSF, IDSR et taux de réforme du modèle Cooperl restent à faire.

### Version 2.15.4 — GTE refondu sur le modèle Cooperl (3 périodes + coûts)

Version Rust 2.15.4 : refonte du GTE (`/gte`), à partir des vrais rapports
GTE/GTTT Cooperl fournis par Emmanuel. Changements :
- **Trois périodes comparées côte à côte** (la plus récente d'abord, comme
  le livret GT-Porc) au lieu d'une seule période isolée — la longueur de
  période choisie ci-dessus (3/12/24/36 mois ou dates personnalisées)
  détermine la durée de chacune des trois colonnes.
- **Nouveau bloc « Résultats & Coûts (€ / truie présente / an) »** : produit
  animaux, marge sur coût alimentaire, alimentation, renouvellement (dont
  semence/IA à part), dépenses de santé — calculé sur les factures/ventes
  réellement enregistrées sur l'élevage entier pour chaque période. Ce
  volet économique manquait entièrement à l'ancien GTE, qui n'affichait que
  le technique.
- **En-tête avec le nom de l'élevage** (paramètre déjà saisi ailleurs dans
  l'application), pour ressembler à l'en-tête du rapport Cooperl.
- Les cases à cocher pour masquer un bloc ou une ligne (ajoutées en 2.15.3)
  restent disponibles sur cette nouvelle mise en page.

Le rapprochement avec le GTTT (indicateurs de reproduction : ISSF, taux de
réforme, IDSR…) n'est pas dans cette version — l'essentiel des données
nécessaires (réformes datées, causes de sortie, historique des saillies par
truie) est déjà saisi ailleurs dans l'application ; les relier demandera un
travail spécifique à part.

### Version 2.15.3 — filtres de lignes sur les rapports GTE et coûts de bande

Version Rust 2.15.3 : sur la fiche bande, le « Détail des dépenses » propose
des cases à cocher par catégorie et par fournisseur (ex. exclure un
fournisseur de semence comme Yxia ou DanBred) — le total affiché se
recalcule en direct. Sur le GTE, chaque bloc et chaque ligne d'indicateur
peuvent être masqués individuellement (choix mémorisé sur l'appareil),
pour ne garder que ce qui compte à l'impression ou à la lecture. D'après
les modèles GTE/GTTT Cooperl fournis par Emmanuel : un rapprochement plus
complet du GTTT vers ce format (3 années + référence nationale) est prévu
dans une prochaine version.

### Version 2.15.2 — EO_Treizh, EO_Kren et visuel des équipements

Version Rust 2.15.2 : la station Domino de pesée et de tri porte le nom
EO_Treizh. Ajout d’EO_Kren pour la distribution d’aliment filaire :
passerelle Kren-Link en Ethernet/PoE, nœuds Kren-Node sur bus CAN. Les pages
« Mes équipements » utilisent maintenant le visuel sombre de supervision
testé, sans modifier le thème général du logiciel.

### Version 2.15.1 — seuil de la panne de ventilation corrigé

Version Rust 2.15.1 : l'alerte « Ventilation commandée à X % depuis 20 min
sans effet » (`eo-regul`) se déclenchait dès que la commande dépassait 60 %,
alors que le commentaire du code visait une ventilation « à fond » — à 66 %,
le régulateur a encore de la marge pour pousser plus fort, ce n'est donc pas
forcément une panne de ventilateur, de gradateur ou de trappe : la
température peut simplement mettre plus de 20 minutes à redescendre par
forte chaleur. Le seuil passe à 95 % (commande **et** minimum sur la
fenêtre de 20 minutes) pour ne déclencher cette alerte critique que lorsque
la ventilation tourne vraiment à son maximum sans effet.

### Version 2.15.0 — équipements EO_Awel, EO_Laezh et EO_Treizh

Version Rust 2.15.0 : nouvelle rubrique « Mes équipements » après « Ma
gestion ». EO_Awel regroupe la ventilation existante ; EO_Laezh prépare la
supervision de la machine à lait pour porcelets ; EO_Treizh prépare la
supervision de la station Domino de pesée et de tri. Les deux derniers écrans
signalent clairement qu'ils sont en préparation tant que leurs automates ne
sont pas raccordés.

### Version 2.14.9 — limiter la longueur de l'historique d'une truie, emplacement en lecture seule

Version Rust 2.14.9 : dans la fiche truie, onglet « Historique », un menu
« Afficher » permet de réduire la liste (10 / 20 / 50 derniers événements ou
tout afficher) au lieu de toujours tout dérouler — utile pour les truies avec
beaucoup de rangs. Sur la fiche bande, le tableau « Emplacement actuel »
renomme la colonne en « Case » (c'est déjà la case où se trouvent les porcs)
et retire le formulaire de modification directe de l'effectif, pour éviter
une correction accidentelle en dehors du suivi des mouvements.

### Version 2.14.8 — modes Simple/Complet pour site et salle, comparaison par salle/site

Version Rust 2.14.8 : « Ajouter un site / une zone » et « Ajouter une salle »
proposent maintenant aussi les modes Simple/Complet. Toutes les infos du mode
complet servent désormais à un rapport de densité : la longueur × largeur
d'une salle alimente deux nouvelles cartes, « Comparaison porcs / m² par
salle » et « ... par site », qui fonctionnent même sans secteur/surface
réglés case par case (repère moins précis que la surface utile, mais
disponible dès la création de la salle).

### Version 2.14.7 — modes Simple/Complet à la création d'une case

Version Rust 2.14.7 : le formulaire « Ajouter une case » propose maintenant
deux modes. Simple : Salle, Nom, Places porcs, N° vanne. Complet : en plus,
places truies, RFID, et les repères de surface complets (secteur, logement,
m² ou longueur × largeur, poids, objectif) saisis en une seule fois — plus
besoin de rouvrir « Régler les dimensions et le secteur » juste après la
création.

### Version 2.14.6 — correction de la page blanche sur erreur d'import

Version Rust 2.14.6 : le mécanisme qui affiche les erreurs de saisie sur
place (sans recharger la page ni perdre ce qui était rempli) excluait par
erreur tout formulaire dont l'adresse contient « pdf » ou « csv » — y compris
les formulaires d'**import** de fichiers eux-mêmes (ex. `/economique/import-pdf`).
Une erreur sur ces formulaires (mauvais fichier, trop de PDF sélectionnés...)
provoquait donc une vraie navigation vers une page d'erreur nue, avec perte
du formulaire. Corrigé : seuls les formulaires qui ne postent pas de fichier
(téléchargements) sont désormais concernés par cette exclusion.

### Version 2.14.5 — comparaison porcs / m² par stade

Version Rust 2.14.5 : nouvelle carte sur Structure regroupant, par stade
(verraterie, gestantes, maternité, PS, PE, engraissement), le total des porcs
présents et de la surface utile déclarée sur les cases de ce stade, avec le
ratio m²/porc résultant.

### Version 2.14.4 — surface disponible saisissable à la création d'une case

Version Rust 2.14.4 : le formulaire « Ajouter une case » n'acceptait que les
places porcs/truies ; il fallait ensuite ouvrir le formulaire séparé
« Repères de surface » pour indiquer les m². Ajout d'un champ « Surface
disponible (m²) » directement à la création — secteur/logement restent à
préciser plus tard si le calcul de densité réglementaire est utile.

### Version 2.14.3 — nombre de bandes et part par bande sur les achats génétique

Version Rust 2.14.3 : sur la page Génétique, une facture « Toutes les bandes »
n'indiquait pas sur combien de bandes le montant était réellement réparti.
Ajout du nombre de bandes concernées et du montant réparti par bande.

### Version 2.14.2 — page Génétique recentrée sur les achats réels

Version Rust 2.14.2 : la page « Génétique » affichait un catalogue fournisseur
complet (40 verrats DanBred, référence externe non liée à l'élevage) au-dessus
des lignées suivies. Remplacé par la liste réelle des achats de génétique
(verrats, cochettes, redevances) déjà enregistrés dans Économie — date,
fournisseur, désignation, montant et bandes concernées.

### Version 2.14.1 — frise du cycle sur une seule ligne

Version Rust 2.14.1 : la grille CSS de la frise « Avancement du cycle » (page
d'accueil) était réglée sur 8 colonnes alors que la frise compte 9 étapes
(IA, Écho, Gestante, Maternité, Mise-bas, Sevrage, Transfert, Finition,
Départ abattoir) — la 9ᵉ étape (Départ abattoir) débordait donc toujours sur
une deuxième ligne. Corrigé à 9 colonnes.

### Version 2.14.0 — thème sombre du plan du site

Version Rust 2.14.0 : la page « Plan du site » adopte un thème sombre dédié
(fond bleu nuit, accents cyan), avec une carte par salle affichant
température, consigne, humidité et ventilation en direct, un statut coloré
(Normal / À surveiller / Ventilation en repli), une courbe 24 h construite à
partir de l'historique réellement enregistré, une jauge de ventilation
moyenne et les alarmes actives. Le reste de l'application garde son thème
clair habituel pour l'instant.

### Version 2.13.1 — correctif d'envoi de l'image de fond

Version Rust 2.13.1 : l'import de l'image de fond du plan échouait pour les
fichiers de plus de 2 Mo (limite de requête par défaut). La route accepte
maintenant jusqu'à 6 Mo, comme les autres imports de fichiers de
l'application.

### Version 2.13.0 — image de fond et blocs libres sur le plan

Version Rust 2.13.0 : le plan du site accepte maintenant une image de fond
(votre propre plan de bâtiment, importé depuis l'éditeur) affichée sous les
salles, et des blocs libres positionnables (titre, texte, lien) pour tout ce
qui n'est pas une salle. Un aperçu du plan apparaît aussi sur la page
d'accueil.

### Version 2.12.0 — plan visuel du site

Version Rust 2.12.0 : nouvelle page « Plan du site » (`/structure/plan`), un
plan visuel du bâtiment où chaque salle affiche sa température et son
humidité en direct. La position et la taille de chaque salle se règlent une
fois, à la souris, dans l'éditeur réservé aux administrateurs
(`/structure/plan/editer`) — rien n'est codé en dur, donc la même page sert
n'importe quel élevage : il suffit d'y placer ses propres salles.

### Version 2.11.4 — fiabilisation de l'affichage en direct

Version Rust 2.11.4 : la page Ambiance actualise maintenant aussi ses états
visuels (Normal, À surveiller, Ventilation en repli) et la couleur des tuiles
quand de nouvelles mesures arrivent. La comparaison des codes de bande ne
confond plus des codes distincts ayant les mêmes chiffres.

### Version 2.2.76 — fiabilisation des saisies

Version Rust 2.11.3 : le n° de marquage officiel d'une bande se déduit
maintenant automatiquement du site et du code (ex. site « 35XY1 » + code
« B3.19 » → « FR35XY119 ») et se recalcule à chaque changement de site —
la sélection manuelle dans une liste pouvait laisser deux bandes distinctes
avec le même numéro si l'une changeait de site sans que le numéro suive
(cas réel trouvé : B1.05 et B2.07 partageaient le même numéro). Sur la carte
d'une bande, « Écho confirmée » et « Réussite à l'écho » remontent au début
de la ligne de statistiques (avant « Truies ayant mis bas »), dans l'ordre
chronologique du cycle. Les tuiles Température/Hygrométrie/Ventilation
affichent désormais une petite courbe des dernières 48 h.

Version Rust 2.11.2 : le stade affiché en tête de la carte d'une bande sur
le Centre de pilotage pouvait rester « Lactation » alors que les animaux
étaient déjà physiquement en post-sevrage ou en engraissement (sevrage fait
par un simple mouvement de case, sans passer par l'événement dédié) — le
stade se déduit maintenant en priorité de l'emplacement réel des animaux.
L'encart « Emplacements actuels et ventilation » est aussi déplacé juste
sous le numéro de la bande, au lieu d'apparaître plus bas dans la carte.

Version Rust 2.11.1 : page Ambiance & ventilation refaite (chaque salle
affiche température et ventilation en gros, avec une pastille de couleur
résumant son état — normal, à surveiller, ventilation en repli) ; page
Archives dotée d'un bouton « Désarchiver » qui manquait ; vérification à la
création d'une bande renforcée pour repérer un doublon même si le code est
saisi différemment (ex. « 2.33 » vs « B2.33 »).

Version Rust 2.11.0 : climat (température/hygrométrie/ventilation) affiché
dans le bandeau de chaque bande et par emplacement occupé sur la Conduite
des bandes, nouvelle page d'historique complète par salle avec sélection
libre de la période, et correction d'une borne stricte qui pouvait exclure
à tort une mesure d'un historique par plage de dates.

Version Rust 2.10.3 : le jour de présence en maternité (qui pilote la
descente de la consigne) se déduit désormais de la date de mise-bas réelle
des truies présentes quand aucun transfert de bande n'existe pour la salle
— cas systématique en maternité, où les entrées sont individuelles.

Version Rust 2.10.2 : refus d'activer « Mesurer »/« Piloter » une salle sans
adresse d'automate réellement saisie (le champ affichait une adresse
d'exemple grisée facile à confondre avec une vraie valeur), badge « non
renseignée » si le cas existe déjà, et correction du menu « Sortie
ventilation » qui proposait le chemin de lecture au lieu du chemin
d'écriture d'un point.

Version Rust 2.10.1 : menus déroulants pour le raccordement des salles
(entrées température/hygrométrie/luminosité, sortie ventilation, adresse de
l'automate) — proposent les capteurs déjà rangés dans l'inventaire IPX,
ceux affectés à la salle en tête de liste, au lieu d'un champ texte vide.

Version Rust 2.10.0 : seuils d'alerte température/hygrométrie affichés
directement sur chaque salle de la page Ambiance (au lieu d'être cachés dans
Réglages), et trois graphiques par salle (température, hygrométrie,
ventilation) sur les dernières 48h, tracés dans le navigateur à partir de
l'historique déjà enregistré, avec les seuils réglés en pointillés sur la
courbe.

Version Rust 2.9.2 : correction du contrôle de restauration de sauvegarde,
qui comparait à tort contre le schéma de la base *actuelle* au lieu du socle
historique stable — toute sauvegarde antérieure à une nouvelle table ajoutée
par une mise à jour depuis était refusée à tort, message désormais précis
sur la raison exacte du refus.

Version Rust 2.9.1 : liste déroulante de capteurs analogiques connus (TC100,
TC4012, LS100, TC5050, RH-SH100, pinces X400CT, X200PH, X200ORP) qui
préremplit la formule de conversion sur la carte de l'automate et
l'Explorateur.

Version Rust 2.9.0 : formule de conversion texte (ex. sonde TC100) pour les
entrées analogiques enregistrées via la carte de l'automate ou l'Explorateur
— X représente la valeur brute, opérateurs + - * / ^ et parenthèses acceptés,
priorité sur coefficient/décalage, jamais de valeur fabriquée si la formule
est invalide.

Version Rust 2.8.0 : dimensions de salle (longueur/largeur/hauteur) avec
ventilateurs déclarés (position, fonction extraction/insufflation, voie,
débit) pour un taux de renouvellement d'air calculé plutôt que deviné,
observations comportementales (cannibalisme, queue/oreille mordue) croisées
avec le climat du jour par salle dans une nouvelle page « Comportement &
climat », panneau « Éclairage » sur la page Ambiance (on/off manuel par
sortie IPX déclarée, sans extinction automatique pour l'instant) — avec
correction du garde-fou de régulation, qui protège désormais la seule sortie
ventilation réécrite par eo-regul au lieu de bloquer toute commande dans une
salle pilotée — et préconditionnement des salles : hypothèse d'arrivée d'une
bande par salle qui démarre le préchauffage (jour 0 de la courbe) avant le
transfert réel, avec priorité au vrai transfert et expiration automatique
après 48h sans arrivée.

Version Rust 2.7.0 : classement des objets de l'automate par nom (motifs de
section), capacités des bâtiments sans valeur préremplie.

Version Rust 2.6.0 : carte de l'automate — les entrées et sorties rangées par
bloc matériel, affectation d'une salle en un geste, commande des sorties.

Version Rust 2.5.1 : explorateur IPX corrigé sur installation réelle — filtrage
par objet, liste non tronquée, gabarits d'API conformes au firmware V5.

Version Rust 2.5.0 : inventaire nommé des entrées et sorties de l'automate,
commande manuelle d'une sortie, et relevé automatique quotidien des compteurs
d'eau et d'électricité vers le suivi existant.

Version Rust 2.4.0 : entrée de pharmacie par scan du Data Matrix de la boîte
(produit reconnu, lot et péremption relevés automatiquement, apprentissage des
codes au premier scan).

Version Rust 2.3.1 : page de diagnostic de l'automate IPX800 (état en direct,
relevé des identifiants, réglage de l'accès depuis l'interface).

Version Rust 2.3.0 : le logiciel devient EO_Sevel et intègre l'ambiance et la
régulation de ventilation (démon eo-regul séparé, consigne suivant l'âge de la
bande, repli de sécurité sur mesure douteuse, historique replié). Rappel de la
version précédente — correction du sevrage rapide (enregistrement atomique,
effectifs des cases, contrôles des doublons et des destinations), des sorties
pharmacie liées aux traitements et des alertes calculées depuis leur date de fin.
Les transferts de truies futurs ou antérieurs à un transfert enregistré sont
refusés. Docker embarque les ressources nécessaires et utilise Cargo.lock.
Neuf tests de non-régression couvrent les scénarios corrigés.

Pour un traitement ancien non traçable ou après un inventaire, l'option
« Corriger uniquement l'historique » permet une régularisation manuelle du stock.

La vérification des imports a identifié trois anomalies encore à traiter :
perte de lignes répétées lors du remplacement d'une facture, collision de
références entre fournisseurs et conservation de l'ancienne bande lorsqu'un
apport remplacé est explicitement laissé sans bande.

### Version 2.2.75 — traitement sur plusieurs jours et sortie de stock automatique

Le formulaire « Traitement » de la fiche truie (utilisé entre autres pour la
synchronisation des chaleurs à l'Estrogène / P.G. 600, sur 18 jours) n'avait
qu'une seule date. Il a maintenant une date de début et une date de fin,
pré-remplie automatiquement à 18 jours après la date de début (modifiable).

Autre point soulevé : l'inventaire quotidien de la pharmacie n'était pas mis
à jour pour ces traitements longs, obligeant à sortir le stock à la main
chaque jour. Désormais, dès l'enregistrement du traitement, une dose par
jour de la période est automatiquement sortie du produit concerné dans le
stock pharmacie, avec un mouvement daté et noté (« Traitement du … au …,
1 dose/j ») — un seul geste couvre les 18 jours. Si le stock est
insuffisant, il est ramené à 0 (jamais négatif) et l'écart est signalé dans
les journaux du serveur pour être corrigé au prochain inventaire ; la
saisie du traitement elle-même n'est jamais bloquée pour autant.

### Version 2.2.74 — liste de suggestions pour le type de salle

Le champ « Type » du formulaire « Ajouter une salle » (Structure) était un
texte libre, sans liste. Il propose maintenant les types reconnus par
l'application (Verraterie, Maternité, Post-sevrage, Engraissement,
Quarantaine, Local technique) via une liste de suggestions, tout en
restant modifiable librement — un élevage peut avoir un type de salle qui
ne figure pas dans cette liste. Les quatre premiers sont ceux dont
l'application déduit automatiquement le stade des cases qu'ils contiennent.

### Version 2.2.73 — retours de terrain sur la réussite à l'écho et le cycle

Le repli ajouté en 2.2.72 ne se déclenchait que si `cs_truies_saillies` était
renseigné en base ; sur une bande où ce compteur est vide (import partiel,
bande créée directement dans l'appli), le taux retombait quand même sur les
seuls événements IA individuels, encore minoritaires sur le terrain. Un
dernier repli utilise maintenant l'effectif réel de la bande quand ni les
IA individuelles ni le compteur historique ne donnent de dénominateur
fiable. Le calcul distingue aussi désormais pleines et vides.

L'encart réussite à l'écho, qui occupait une section à part en haut de la
fiche bande, est déplacé dans la rangée de petites cases techniques
(Truies actuelles, Portées, Nés vifs…) où il était attendu.

Sur l'accueil, la frise de la bande restait bloquée sur « Échographie »
pendant toute la gestation, de l'écho jusqu'à l'entrée en maternité. Un
repère « Gestante » est inséré entre les deux : l'écho reste un contrôle
ponctuel, la bande devient gestante juste après. L'export calendrier
(.ics) utilisait le jour de l'étape comme identifiant unique — deux étapes
au même jour auraient produit le même événement en double ; il utilise
maintenant la position de l'étape.

Enfin, une bande active sans date de mise-bas renseignée (contrôle qualité
d'Archives) est maintenant complétée automatiquement dès qu'une IA existe
pour elle : date = moyenne des IA de la bande + durée de gestation réglée
dans Paramètres. Exécuté au démarrage du serveur pour les bandes déjà
concernées, et à chaque nouvelle IA enregistrée pour les suivantes. Une
date déjà renseignée n'est jamais modifiée.

### Version 2.2.72 — taux fiable sur les bandes historiques, réussite par emplacement

Le taux de réussite à l'écho affichait 1 IA / 1 pleine sur une bande de 30
truies reprise de l'historique 1.65 : ces bandes n'ont jamais eu d'IA saisie
individuellement, seul le compteur global `cs_truies_saillies` existe. Le
calcul se rabat désormais sur ce compteur quand aucune IA individuelle
n'est enregistrée, plutôt que d'afficher un taux basé sur une poignée de
saisies récentes.

Nouveau : la page Structure affiche pour chaque case/vanne son taux de
réussite à l'écho, toutes truies et toutes bandes confondues — y compris
celles réformées ou déplacées depuis. La case est fixée sur l'événement au
moment de la saisie et ne bouge plus ensuite, ce qui permet
de repérer un emplacement où les truies reviennent souvent vides
(ventilation, courants d'air…) sans attendre que l'IA soit tracée
individuellement.

### Version 2.2.71 — réussite à l'écho visible sur l'accueil

L'encart de la 2.2.70 n'existait que sur la fiche bande ; il fallait l'ouvrir
pour le voir. La carte de chaque bande sur l'accueil affiche désormais aussi
la date et le résultat de la dernière écho enregistrée, ainsi que le taux de
réussite. Le calcul est partagé entre l'accueil, la liste des bandes et la
fiche bande via une seule fonction (`band_reproduction_stats`), au lieu
d'être dupliqué.

### Version 2.2.70 — taux de réussite à l'écho sur la fiche bande

La fiche bande affiche désormais un encart en haut de page : truies
inséminées (IA), truies confirmées pleines à l'écho, et le taux de réussite
correspondant. Il se met à jour dès qu'une écho positive est enregistrée
via la saisie groupée. Le stade « Gestation » affiché sur l'accueil pour la
bande, lui, dépendait déjà d'une écho confirmée positive — il fonctionne de
nouveau depuis la correction du bug de la 2.2.69.

### Version 2.2.69 — saisie groupée « Écho pleine/vide/douteuse » réparée

Même famille de bug que la 2.2.63 : l'action groupée « Appliquer aux truies
cochées » sur la fiche bande (Écho — pleine/vide/douteuse, sevrage) écrivait
dans `evenement` sans préciser `suivi_actif`, en comptant sur le `DEFAULT 0`
du schéma. Les bases réelles, héritées de la 1.65 ou créées avant l'ajout de
ce défaut, portent la colonne sans lui — `CREATE TABLE IF NOT EXISTS` ne
retouche jamais une table déjà existante. L'écriture échouait donc sur le
terrain (`NOT NULL constraint failed: evenement.suivi_actif`) tout en passant
les tests. La colonne est désormais fournie explicitement, comme partout
ailleurs dans le code.

### Version 2.2.68 — accès public en mode démo clarifié

Le calcul des pages accessibles sans connexion mélangeait `&&` et `||` sans
parenthèses : en mode démo, seule `/login` restait réellement publique, le
reste de la condition étant silencieusement neutralisé par la priorité de
`&&`. Le comportement obtenu était correct mais totalement illisible — un
prochain ajout de chemin public aurait pu casser cette hypothèse sans que
personne ne s'en aperçoive. La condition est réécrite explicitement, avec un
commentaire qui documente l'intention (le tunnel de commande en vente
directe est fermé en mode démo).

Nettoyage annexe : `/administration` figurait dans la liste des chemins
réservés aux administrateurs alors qu'aucune route de ce nom n'existe — entrée
morte retirée.

### Version 2.2.67 — la dictée confrontée au terrain

Premières dictées en bâtiment, et trois défauts que seul l'usage pouvait
montrer.

Le moteur ne connaissait pas le vocabulaire : « porcelets écrasés » ressortait
en « pour se les écraser », « par la truie » en « sur le trouille ». Une amorce
de contexte lui est désormais donnée — truie, cochette, porcelets, mise bas,
sevrage, écrasés, chétif, splayleg — ce qui oriente le décodage vers les mots
qu'on attend réellement.

La transcription d'une suite de chiffres ajoute ou perd un chiffre : six
chiffres dictés ressortaient en sept ou huit. Exiger une correspondance exacte
revenait à rejeter une dictée pourtant compréhensible. Le numéro entendu est
maintenant rapproché des numéros réels du cheptel, fenêtre par fenêtre : les
truies à deux chiffres près sont proposées, et l'éleveur tranche d'un tap. Rien
n'est choisi d'office — désigner une truie au hasard serait pire que de dire
qu'on n'a pas compris.

Enfin, transcrire demande une dizaine de secondes sur une machine à deux cœurs,
et l'écran ne le disait pas : la barre défilait sans repère, ce qui passe pour
une panne. Un compteur affiche maintenant les secondes écoulées, et au bout
d'une minute la requête est abandonnée avec un message plutôt que de laisser
attendre indéfiniment.

### Version 2.2.66 — la saisie rapide reprise à partir du terrain

Neuf champs pour déclarer deux porcelets écrasés : la saisie rapide demandait
ce que le serveur savait déjà. Le stade se déduit de la bande ou de la case,
l'âge se calcule depuis la mise-bas — les deux champs disparaissent. Restent la
truie, le nombre, la cause et la date ; la case d'origine et le poids, utiles
hors maternité, passent sous un dépliant. La case d'origine ne propose plus que
les cases où la bande se trouve vraiment, au lieu de toutes celles de
l'élevage : trois entrées à lire plutôt que cinquante.

L'observation en texte libre quitte la perte et le sevrage. Elle ne ressort
dans aucune analyse, et le principe du logiciel est que tout puisse être étudié
ensuite ; un champ que rien ne relit allonge l'écran sans rien apporter.

L'âge des pertes, désormais toujours calculé, l'est plus solidement : une truie
qui a changé de bande depuis sa mise-bas ne fait plus perdre l'information.
C'est lui qui permet d'étudier à quel moment de la lactation les pertes
surviennent.

À la mise-bas, la délivrance se répond par deux boutons Oui et Non au lieu d'un
menu déroulant — un geste au lieu de trois — et la surveillance devient un
interrupteur qui se voit. Un champ splayleg apparaît, avec ce qu'il faut savoir
écrit à côté : ces porcelets sont vivants, ils sont déjà comptés dans les nés
vifs et ne doivent pas en être retirés. Le nombre est conservé sur la truie, où
il sert de critère de sélection des mères à cochettes.

Un mouvement peut désormais porter sur une truie seule, et non plus seulement
sur une bande ou une case : c'est le cas le plus courant en verraterie comme en
maternité. La recherche, jusque-là absente de cet écran, filtre les trois à la
fois.

Nouvelle entrée « Nouvelle cochette » : une cochette entre au cheptel avec son
numéro de travail, son numéro national, sa RFID, sa date de naissance, son
poids d'entrée, sa race, sa lignée, son père et sa mère. Ces informations ne se
retrouvent plus après coup alors qu'elles conditionnent l'analyse de toute sa
carrière. Le poids rejoint les mesures de la truie, un numéro déjà porté est
refusé.

La conduite des bandes ne se rappelle plus en haut de la page Bandes : elle se
règle dans Paramètres, où elle a toujours vécu.

### Version 2.2.65 — savoir que ça écoute, et où ça en est

Retour de terrain sur la dictée : l'attente était aveugle. On ne voyait ni que
le micro captait, ni que le serveur travaillait, et quelques secondes de silence
passent pour une panne — l'éleveur appuie une seconde fois et perd sa dictée.

Le panneau montre maintenant un chrono qui avance et une barre de niveau
sonore : un micro coupé donne une barre plate, ce qu'aucun message ne dirait
aussi vite. Le téléphone vibre au début et à la fin de l'écoute, ce qui compte
quand l'écran n'est pas sous les yeux. L'analyse annonce ses étapes — envoi,
puis transcription — avec une barre qui défile, et l'enregistrement final fait
de même. Au-delà de vingt secondes la dictée s'arrête seule : ce n'est plus une
dictée, et transcrire du bruit de bâtiment ne fait qu'allonger l'attente.

La transcription utilise désormais tous les cœurs de la machine au lieu des
quatre que whisper.cpp prend par défaut, et sa durée est journalisée : c'est la
seule mesure qui permette de décider s'il faut un modèle plus léger. Le réglage
`EO_VOCAL_THREADS` permet de la borner sur un serveur partagé.

Le bouton micro se place enfin au bout de la barre du haut, à droite.

### Version 2.2.64 — la dictée depuis le téléphone

La brique serveur de la 2.2.63 n'avait pas d'interface : il fallait passer par
l'API pour dicter. Un bouton micro apparaît maintenant en haut à droite de
l'écran, sur téléphone uniquement — c'est en bâtiment, les mains prises, qu'on
dicte ; au bureau le clavier va plus vite.

Un appui ouvre l'écoute, un second l'arrête et lance l'analyse. L'écran de
relecture montre alors la truie reconnue, sa bande, la date de mise-bas et
surtout l'effectif encore présent sous la mère : annoncer trois écrasés sur une
portée qui n'en compte plus qu'un se voit avant d'enregistrer, pas après. Le
texte transcrit est rappelé en petit, ce qui permet de distinguer d'un coup
d'œil une erreur de transcription d'une erreur d'analyse.

Tout reste modifiable avant validation — truie, nombre, cause, date — parce que
corriger un champ doit rester plus rapide que redicter. Quand le numéro compris
n'existe pas au cheptel, les numéros voisins sont proposés en boutons : un tap
suffit. Rien n'est enregistré tant que le bouton n'a pas été pressé, et
l'enregistrement passe par les mêmes contrôles que la saisie manuelle.

Le micro exige une connexion sécurisée : en http simple, le navigateur refuse
l'accès et le panneau le dit clairement plutôt que d'échouer en silence.

### Version 2.2.63 — saisie vocale, et pertes de porcelets réparées

Les pertes de porcelets saisies depuis le panneau rapide échouaient sur une
page d'erreur renvoyant au journal. La colonne `declarationmort.horodatage` est
NOT NULL ; le schéma neuf lui donne une valeur par défaut, mais les bases
héritées de la 1.65 portent la colonne sans défaut, et `CREATE TABLE IF NOT
EXISTS` ne redéfinit jamais une table déjà présente. L'écriture qui s'en
remettait au défaut passait donc tous les tests et échouait sur une base
d'élevage réelle — pour la saisie rapide comme pour la déclaration de mortalité
en engraissement. L'horodatage est désormais écrit explicitement, et un test
recrée la table telle que la version Python la créait.

Première brique des ordres à la parole : l'application mobile enregistre
l'énoncé, le serveur le transcrit et le comprend, l'éleveur relit à l'écran, et
rien n'est enregistré avant sa validation. Un ordre ressemble à « truie cinq
zéro zéro trois deux cinq, deux porcelets écrasés » — les numéros se dictent
chiffre par chiffre, la forme qui résiste le mieux au bruit d'un bâtiment.
L'analyse est déterministe, sans modèle de langue : elle ne peut pas inventer un
numéro qui n'a pas été prononcé, et les causes proposées sont uniquement celles
configurées dans l'élevage. Quand le numéro compris n'existe pas au cheptel, les
numéros voisins sont proposés plutôt que la saisie rejetée. La validation passe
par les mêmes contrôles que la saisie manuelle. Les enregistrements audio sont
conservés dix jours pour diagnostiquer les dictées mal comprises, puis effacés ;
le texte transcrit reste. La transcription (whisper.cpp) est optionnelle : sans
elle, l'analyse d'un texte déjà transcrit fonctionne.

### Version 2.2.62 — barre du bas réellement visible sur téléphone

La barre de navigation du bas était bien fixée à l'écran, mais un seul élément
trop large — un tableau non encadré, par exemple — suffisait à élargir la page :
le navigateur affichait alors tout dézoomé et ancrait la barre en bas d'une zone
plus grande que l'écran, obligeant à descendre jusqu'en bas pour la voir. Les
tableaux qui n'étaient pas déjà dans un cadre défilant le sont désormais, et la
page ne peut plus dépasser la largeur de l'écran sur téléphone.

### Version 2.2.61 — navigation refondue avant les essais éleveurs

Neuf menus déroulants deviennent quatre rubriques nommées comme on travaille :
Aujourd'hui, Mes animaux, Mes résultats, Ma gestion. Les cinq écrans d'analyse
(GTTT, productivité, GTE, IFIP, retours d'abattoir) sont réunis sous une seule
porte. Les menus s'ouvrent au clic et non plus au survol — le survol est
intenable au doigt et invisible au clavier ; Échap et le clic à côté referment.
Chaque page indique désormais où elle se trouve : rubrique soulignée, fil
d'Ariane, et onglets des pages voisines sous le titre. Chaque entrée de menu
porte une ligne d'explication, ce qui lève le jargon (GTTT, GTE, IFIP) pour qui
découvre le logiciel. Sur téléphone, la navigation descend sous le pouce avec une
barre fixe en bas dont le bouton central ouvre la saisie rapide. La recherche est
sortie du fouillis, et le menu du compte réunit enfin mot de passe, aide et
administration. Des tests interdisent désormais un lien de menu sans page et une
section d'accès sans entrée de menu.

### Version 2.2.60 — imports de factures et de ventes plus tolérants

Un PDF illisible n'entraîne plus le rejet des autres fichiers du même dépôt, et
une ligne incomprise n'empêche plus d'importer les lignes voisines : les lignes
écartées sont listées, à saisir à la main si besoin. Une référence déjà
enregistrée n'est plus une impasse : la ligne propose le remplacement, à cocher
document par document, ce qui permet de reprendre une facture corrigée par le
fournisseur. Un fichier dont l'aperçu a expiré ou été annulé peut être redéposé.
Nouveauté : un import CSV des factures tous secteurs (aliment, vétérinaire,
semence, génétique) sert de porte de sortie quand le PDF du fournisseur n'est pas
reconnu, avec le même aperçu et le même choix des bandes. Les PDF scannés passent
par la reconnaissance de caractères lorsque poppler-utils et tesseract-ocr sont
installés sur le serveur. La frappe des synthèses Uniporc n'est plus figée à la
forme DA000 et les valeurs sont lues derrière leur libellé plutôt qu'à une
position de colonne. Enfin, l'import économique suit désormais les mêmes droits
que la saisie économique manuelle.

### Version 2.2.59 — GTE imprimable et saisies sans rechargement

La page GTE s'imprime en A4 paysage : tableaux déroulés en entier, en-têtes de
colonnes répétés sur chaque page, filtres de période remplacés par un rappel des
dates. Partout ailleurs, l'enregistrement d'une modification ne recharge plus la
page d'un coup : le contenu est remplacé sur place et la position de lecture est
conservée. Une erreur n'ouvre plus une page séparée, elle s'affiche dans un
encart en haut de la page en cours.

### Version 2.2.58 — synthèse GTE à la structure du livret GT-Porc

Le filtre de période ajouté en 2.2.56 s'applique au détail par lot. La 2.2.58
ajoute au-dessus la synthèse que publie le livret GT-Porc : l'élevage entier
sur la période, en quatre blocs (résultats techniques, post-sevrage,
engraissement, sevrage-vente), avec la référence nationale de l'orientation
active et l'écart. C'est cette présentation qui rend la comparaison possible.

La synthèse réutilise les bornes du sélecteur existant plutôt que d'en poser
un second — deux sélecteurs sur le même écran donneraient deux réponses à la
même question. Sans bornes saisies, elle prend les douze mois glissants et le
dit : une mise à l'année sur une période indéterminée n'aurait aucun sens.

Deux précautions assumées : les indicateurs IFIP « technique » et
« standardisé » reposent sur des courbes de croissance non publiées et ne sont
pas reproduits — tiret et raison affichés, plutôt qu'un chiffre faux qui
invaliderait la comparaison ; les poids vifs sont déduits des poids carcasse
au rendement forfaitaire de 76,5 % retenu par le livret lui-même, modifiable
par le réglage `rendement_carcasse_pct`. Les indicateurs qui demandent une
pesée au changement de salle affichent la même mention et se rempliront seuls
si ces pesées sont saisies un jour.

Un vrai bug trouvé en confrontant les ordres de grandeur aux références : la
consommation d'aliment par truie utilisait l'aliment total de l'élevage et
sortait à plus de 7 000 kg contre une référence à 1 258 — le livret ne compte
à cette ligne que l'aliment des truies. Le calcul passait tous les tests
unitaires ; seule la comparaison l'a révélé. Un test fige désormais l'écart
maximal admis sur sept lignes.

### Version 2.2.57 — historique GTE conservé

- Les bandes archivées restent visibles dans la GTE dès qu’elles possèdent des ventes, des charges d’aliment, des achats ou des effectifs.
- Le filtre de période continue de s’appliquer aux chiffres historiques sans masquer les lots clôturés.

### Version 2.2.56 — périodes GTE, accès et mortalité fiable

- Résultats GTE filtrables entre deux dates, avec raccourcis sur les 3, 12, 24 et 36 derniers mois.
- Présentation clarifiée des rôles et pages visibles de chaque utilisateur.
- La mortalité sous la mère reste indéterminée avant un sevrage réellement enregistré, au lieu d’afficher 100 % à tort.

### Version 2.2.55 — découverte du serveur sur le réseau local

Le serveur s'annonce en mDNS/DNS-SD (`_eosuivi._tcp.local.`) avec son port, sa
version et le nom de l'élevage. Prépare l'application mobile : beaucoup
d'élevages n'ont aucun accès internet — ni nom de domaine, ni certificat, ni
DNS — et le téléphone doit trouver le serveur seul sur le réseau. L'annonce
n'est jamais bloquante (multicast filtré ou interface absente n'empêchent pas le
démarrage) et se coupe avec `EO_MDNS=0`.

### Version 2.2.54 — progression des bandes et commandes clients

- Statistiques de mise bas par bande : truies ayant mis bas, porcelets nés et moyenne par truie.
- Flèche d’avancement, stades réels de Gestation, Lactation, Post-sevrage et Engraissement, avec bâtiment et salle des animaux.
- Rappel visible du lien et du code permettant au client de modifier sa commande de vente directe.

### Version 2.2.53 — accès utilisateurs, bandes et ventilation économique

- Choix du rôle et des pages visibles pour chaque utilisateur.
- Distinction entre bandes configurées et cycles ouverts sur le tableau de bord.
- Import des factures d’aliment bloqué tant que le site manque ou que le stade ne peut pas être reconnu.

### Version 2.2.52 — coût d'achat en GTE, lignées et import génétique

- GTE : le coût d'achat des animaux reçus (`receptionachat`) est imputé au lot
  comme charge d'entrée. La MSA, qui ne retient que l'aliment, surestimait la
  marge des profils post-sevreur et engraisseur ; la marge brute par truie
  repose désormais sur la marge après cette charge. Sans réception d'achat,
  rien ne change pour un naisseur ou un naisseur-engraisseur.
- Truies rattachables à une lignée du catalogue génétique (`truie.lignee_id`,
  colonne additive) au lieu de la seule race en texte libre, qui est conservée.
  Une lignée encore rattachée à des truies ne peut plus être supprimée.
- Import CSV en masse des factures génétiques : modèle téléchargeable, aperçu
  ligne à ligne et application transactionnelle, comme les imports existants.
- Correction de deux erreurs `clippy` (`nonminimal_bool`) qui faisaient échouer
  l'intégration continue sur Rust stable, donc bloquaient toute fusion.

### Version 2.2.51 — identité visuelle et sécurité des accès

- Identité EI ORY Emmanuel intégrée à la connexion, à l’icône du site et à la barre de navigation, avec adaptation mobile.
- Sessions révoquées après désactivation, changement de droits ou changement de mot de passe.
- Commandes publiques empêchées d’écraser une fiche client à partir du seul numéro de téléphone.
- Exposition HTTP de Docker Compose limitée à la machine locale en l’absence de proxy HTTPS.

### Version 2.2.50 — surfaces des cases et fiabilité des cycles

- Dimensions intérieures ou surface utile par case, secteur, mode de logement, poids de contrôle, objectif et diagnostic documenté de charge.
- Effectifs de portée recalculés par cycle réel, historique de maternité continu et contrôles renforcés sur pertes, adoptions et sevrages.
- Affectations économiques, factures et ventilation des ventes consolidées.

### Version 2.2.49 — économie fictive sur cinq ans

Le portail de démonstration complète son historique pour couvrir cinq ans de
ventes et conserve les sept bandes actives espacées de 21 jours. Il ajoute les
ventes, aliments par stade, frais sanitaires, semences et génétique avec leurs
affectations. Les données restent fictives et ne représentent pas un coût de
production complet. Ajout transactionnel unique, sans réinitialiser les comptes
ni remplacer les saisies existantes ; les bandes déjà renseignées sont exclues.

### Version 2.2.43 — ergonomie et gestion quotidienne

- Modification des mises-bas dans la fiche truie, pertes associées synchronisées et effectifs contrôlés.
- Six critères de sélection, tétines/splayleg, mères choisies surlignées et quatre niveaux de réforme.
- Tâches, réparations et entretien réunis ; notes modifiables et supprimables.
- Choix de semence depuis les factures importées ; relevés d’eau limités au site et bandes modifiables.
- Inventaire CSV des produits et silos avec import atomique et contrôle du stock de référence.
- Page Effectifs retirée ; bandes fantômes v1.14 archivées avant nettoyage (liens d’adoption protégés).
- Plan sanitaire, inséminations et pilotage technique réorganisés.

### Version 2.2.42 — maternité et nourrice artificielle

Adoptions atomiques vers une truie ou une case de nourrice, suivi des lots avec pertes
et sevrage vers le post-sevrage, compteurs de vivants et décès séparés des mort-nés et
momifiés. Les cases peuvent être renommées et leur plafond de porcelets est retiré.
Nouvelles tables additives `adoptionporcelet` et `sortienourrice`, vues de calcul
`portee_effectif` et `nourrice_effectif`. Les références d'historique sont protégées
contre la suppression. Voir la notice utilisateur pour la saisie.


Ce fichier fusionne les anciens audits, listings et listes de modifications.
Les informations devenues obsolètes (anciens comptages de routes, tâches déjà
livrées et doublons) ont été retirées. L'historique destiné aux utilisateurs
est affiché dans l'application sur `/correctifs`; l'historique technique
complet reste disponible dans les commits et demandes de fusion GitHub.

---

## 1. Résumé

Le portage Python 1.65 → Rust est fonctionnellement avancé : le socle
(authentification, SQLite, sécurité, sauvegarde/mise à jour réversible), la
reproduction, les transferts/effectifs, l'économie avec imports PDF, la
productivité (GTTT centralisé), la vente directe, l'eau/électricité et la
saisie rapide sont opérationnels. Les 68 routes historiques encore absentes
après l'audit du 16/08/2026 ont été reliées en 2.2.0 et sont couvertes par un
test de parité (`tests/route_parity.rs`). Le chantier de mise en conformité
avec la spécification complète (types d'élevage, réception d'achats, GTE,
modules optionnels, capacités par étape, prévision d'aliment, rappels
sanitaires, fiche de mise-bas A4 — voir §8) a couvert ses 7 phases fin
août 2026 ; la priorité actuelle porte sur la fiabilité des effectifs
(anciens inventaires incohérents) et les demandes en attente du §3.

---

## 2. Fonctions livrées

- Saisie rapide (bouton « + ») : ELD, poids, NEC, IA, écho, chaleur, mises-bas,
  pertes de porcs et porcelets, sorties, sevrages et mouvements de porcs.
- Centre de pilotage professionnel : huit étapes techniques datées par bande,
  stade actif, progression, prochaine intervention avec délai, effectif et
  site. La feuille de style est versionnée pour empêcher les anciens visuels
  conservés par le navigateur ou Cloudflare.
- Transferts par bande ou unité, avec bâtiment/salle/case de destination.
- Suivi de bande : dates clés, effectif, emplacements, marquage, avance/retard
  sur le départ ou la vente.
- Productivité : GTTT centralisé, objectifs, résultats par bande, données
  techniques d'abattage (TMP, poids, plus-value).
- Économie : coûts par bande, avoirs, valorisations/retenues, variantes
  aliment GR/FE/MI, apports à plusieurs lots.
- Import PDF : aperçu, détection des doublons, transaction globale,
  annulation, journal, import simultané de 1 à 5 PDF (2.2.3).
- Reclassement automatique des avoirs génétiques 1443203 et 1234568, et des
  montants à signe moins final.
- File IA/cochettes après sevrage, affectation groupée à une bande, capacité
  de verraterie paramétrable (31 places par défaut) — 2.2.4.
- Plan sanitaire, pharmacie, liste des porcs traités (hors vaccins).
- Prestataire, RFID, inventaires par case, structure ordonnable,
  eau/électricité, calendrier ICS.
- Sauvegarde SQLite vérifiée, restauration contrôlée, mise à jour Debian
  réversible avec rollback automatique.
- Vente directe : classement filtrable des produits vendus par quantité, kg,
  chiffre d'affaires, prix moyen ou nombre de commandes ; fermeture immédiate
  du formulaire public avec bandeau de fin de vente.
- Tri croissant/décroissant sur les tableaux (classe `.rust-sortable`).

*(Détail des versions : voir la page `/correctifs` de l'application.)*

---

## 3. Reste à faire — priorités

### Fiabilité des données
- [x] Fiabiliser les effectifs réels (anciens inventaires incohérents,
      mortalités avec un stade erroné) — première étape : détection, sans
      correction automatique (l'éleveur reste seul juge de la correction).
      Quatre contrôles ajoutés à l'écran existant `/etat-donnees` (même
      principe que ses contrôles actuels : une valeur à zéro signifie que le
      contrôle est conforme), plutôt qu'un nouvel écran séparé :
      « Cases avec effectif calculé négatif » (mortalités/sorties
      supérieures aux entrées connues depuis le dernier inventaire),
      « Cases dépassant leur capacité déclarée », « Déclarations de
      mortalité sans stade renseigné » et « Porcs charcutiers sans bande
      d'origine ». Vérifié par un test dédié (`etat_donnees_detecte_les_incoherences_deffectif`
      dans `tests/schema.rs`) qui fabrique les quatre situations dans une
      base SQLite en mémoire et vérifie que chaque contrôle les détecte.
- [x] Corriger l'affectation du stade lors des déclarations de mortalité et
      détecter les effectifs incohérents. Les deux points de saisie
      (`/declaration` et la saisie rapide « perte ») laissaient l'utilisateur
      choisir un stade dans une liste fixe indépendante de la case
      sélectionnée, et seul `/declaration` vérifiait l'effectif présent dans
      la case avant d'enregistrer une perte. Le stade est désormais déduit
      automatiquement du type de la salle de la case choisie (mêmes motifs
      que les capacités par étape du §8/Phase 5 — `stade_pour_type_salle`,
      fonction pure testée unitairement), et la saisie rapide applique le
      même contrôle d'effectif insuffisant que `/declaration`. La saisie
      manuelle de « stade » reste utilisée telle quelle quand aucune case
      n'est renseignée (perte sous la mère, cas « Autre »).
- [x] Rattacher les porcs charcutiers à leur bande d'origine (au lieu d'un
      total générique d'engraissement). La donnée existait déjà par bande
      (`total_band_pigs`, utilisé sur la fiche bande), mais l'écran
      Prestataire/Engraissement (`/engraissement`) n'affichait que le
      formulaire de déclaration et le journal de mortalité, sans effectif par
      bande : un prestataire suivant plusieurs bandes ne pouvait pas savoir
      combien de porcs étaient réellement présents pour chacune. Ajout d'un
      tableau « Porcs présents par bande » en tête de cet écran, avec le même
      calcul que la fiche bande (limité aux bandes actives confiées à
      l'engraisseur pour ce rôle, comme le reste de l'écran).

### Conduite d'élevage et productivité
- [x] Produire une GTE complète en complément de la GTTT — déjà livré par le
      chantier §8/Phase 3 (écran `/gte`) ; entrée laissée par erreur dans
      cette liste lors de la clôture du chantier §8, corrigée ici.
- [x] Afficher les ELD dans les fiches truies **sans** garder la moyenne ELD
      par bande. L'historique ELD par truie était déjà affiché sur la fiche
      truie (`/truie/{id}`, section « Mesures ELD, poids et état
      corporel ») ; en revanche `eld_bandes` (moyenne ELD par bande) était
      calculé à chaque chargement de `/productivite` sans être utilisé par
      aucun modèle — code mort supprimé (la moyenne globale `eld_resume`,
      elle, reste affichée et est conservée).
- [x] Afficher TMP et données techniques d'abattage par bande — déjà livré :
      tableau « technique » de `/productivite` (TMP, muscle, plus-value, prix
      net, montant net par bande). Entrée laissée par erreur dans cette
      liste, corrigée ici.
- [x] Afficher stade, emplacement actuel et effectif réel des porcs.
      L'effectif réel était déjà affiché (`suivi_porcs.presents`), mais la
      fiche bande n'avait qu'un journal brut des mouvements (« Derniers
      emplacements enregistrés »), sans vue consolidée. Nouvelle section
      « Emplacement actuel » : une ligne par case où la bande a été
      affectée, avec le stade déduit (même logique que
      `stade_pour_type_salle`, §3 précédent) et l'effectif réellement
      présent dans la case aujourd'hui (`case_pig_count`, temps réel).
      Limite assumée et documentée dans le code : cet effectif compte tous
      les porcs de la case, pas seulement ceux de cette bande, si plusieurs
      bandes y ont été mêlées (le schéma ne trace pas la bande porc par
      porc au-delà du premier mouvement).
- [x] Finaliser la fiche de mise-bas au format A4 définitif — déjà livré par
      le chantier §8/Phase 7 (`/bande/{id}/fiche-mise-bas`). Entrée laissée
      par erreur dans cette liste, corrigée ici.
- [x] Permettre d'ordonner librement les salles dans l'implantation — déjà
      livré : boutons Monter/Descendre sur `/structure`
      (`structure_salle_ordre`, échange transactionnel de l'ordre avec la
      salle voisine du même site). Entrée laissée par erreur dans cette
      liste, corrigée ici.

### Sanitaire
- [x] Rappels sanitaires calculés séparément pour truies, cochettes,
      porcelets et verrats (avec historique). Truies/cochettes/porcelets
      étaient déjà couverts (§8/Phase 6, colonne « Catégorie » = `cible` sur
      `/sanitaire`) ; les verrats restaient un trou documenté (« un verrat
      n'appartient pas à une bande », `acterealise.bande_id` étant
      `NOT NULL`). Fermé par une table additive `acterealiseverrat`
      (mêmes colonnes qu'`acterealise`, sans toucher à sa contrainte
      existante — recréer la table pour l'assouplir aurait été un risque
      inutile sur une base de production) et une route dédiée
      `/sanitaire/fait-verrat`. L'historique « Actes réalisés » réunit
      maintenant bande et verrat par `UNION ALL`. *Limite assumée,
      inchangée :* pas d'échéance calculée pour les rappels verrats (aucune
      date de référence par verrat en base, comme documenté en Phase 6 pour
      les références autres que mise-bas) — seul l'historique était visé ici.
      Un vrai bug SQLite trouvé en écrivant le test dédié
      (`historique_sanitaire_reunit_bandes_et_verrats` dans
      `tests/schema.rs`) : sans alias explicite sur `id`/`date_realise`,
      SQLite refuse l'`ORDER BY` d'un `UNION ALL` (« ORDER BY term does not
      match any column in the result set ») — corrigé avant d'atteindre la
      production.

### Aliment et stock
- [x] Prévision de consommation et de commande d'aliment par bande avant
      rechargement. `/aliment-previsions` calculait déjà « jours avant
      rupture » par silo (§8/Phase 6) mais ne suggérait aucune quantité à
      commander, et n'avait aucune vue par bande. Ajout de deux fonctions
      pures testées (`quantite_a_commander` : tonnage pour ramener le silo à
      sa capacité déclarée ; `commande_urgente` : compare les jours avant
      rupture à un délai de livraison réglable,
      `aliment_delai_commande_jours`, 5 jours par défaut) affichées en badge
      sur chaque silo, et d'une section « Consommation aliment par bande
      (90 derniers jours) » à partir des livraisons déjà rattachées à une
      bande. *Limite assumée :* pas de projection prédictive par bande
      (poids cible/effectif restant varient trop pour un chiffre fiable
      sans intervention de l'éleveur) — visibilité historique par bande,
      volontairement pas une estimation inventée.
- [x] Importer les consommations des machines à soupe. Livré une fois le
      vrai format obtenu (machine Asserva, éleveur DUPONT JEAN, 5 fichiers
      réels fournis). Trois formats CSV coexistent sur ces machines :
      `Histo_dis` (routage formule → vannes, sans quantité), `Histo_Modif`
      (journal de réglages par vanne) et `Histo_fab` (fabrication —
      quantité consigne/reçue d'eau et de chaque produit nommé par gâchée).
      Seul `Histo_fab` porte de vraies quantités consommées ; c'est le seul
      traité (`src/machine_soupe.rs`). Un cinquième fichier fourni (`Sv_7`,
      sans extension) s'est révélé être un instantané interne au format
      binaire propriétaire (chaînes préfixées par leur longueur, confirmé
      par une lecture hexadécimale) — pas un CSV, délibérément pas géré.
      Deux points techniques réels rencontrés en analysant le vrai fichier :
      encodage Windows-1252/Latin-1 (accents sur un octet, ex. 0xE9 pour
      « é »), pas UTF-8 — un décodage direct aurait échoué ou tronqué le
      fichier ; et le même bug de siècle sur les dates à 2 chiffres que
      les imports PDF Cooperl (`chrono` ne préfixe pas l'année de 2000).
      Import en deux étapes comme les truies (`importjournal`/`importligne`) :
      aperçu listant les produits réels distincts trouvés (les 32 slots
      placeholder `Produit_N` jamais configurés sont filtrés), puis écran de
      correspondance manuelle produit → silo — nouveau silo créé à la volée
      si besoin, mais rien n'est deviné automatiquement, comme demandé.
      Nouvelle table additive `consommationsoupe` (garde le nom exact du
      produit machine pour traçabilité). Affichée en complément
      (pas en remplacement) du bilan de matière existant sur
      `/aliment-previsions`, avec un avertissement sur l'unité (litres ou kg
      selon la machine, jamais convertie au hasard) — l'intégrer au calcul
      de « jours avant rupture » est un incrément naturel séparé si le
      besoin se confirme. Testé contre le vrai fichier `Histo_fab01-26.csv`
      (62 gâchées, 2 produits réels identifiés, dates et quantités
      vérifiées une à une) et par 4 tests unitaires dédiés.

### Économie et imports (demandes en attente)
- [x] Permettre deux lots sur une même facture d'apport Cooperl. Le
      découpage par « Bon n° » (`split_lots`/`parse_lot`) gérait déjà
      plusieurs lots en théorie, mais n'avait jamais été exercé par un test
      ni vérifié contre un vrai PDF. Vérifié et corrigé contre neuf vrais
      bordereaux Cooperl (DUPONT JEAN) fournis par l'éleveur, dont un à deux
      lots (APPORT N° 226081200001, Bon n° 35776 et 35777) : les 134 porcs et
      les deux poids/montants par lot se retrouvent exactement, et le net à
      payer global se répartit correctement au prorata entre les deux
      lignes de vente. Trois vrais bugs trouvés et corrigés au passage :
      1) un bordereau Cooperl généré par « LDPRX 4.54 » a un octet
      `startxref` qui pointe à côté du mot-clé `xref` (décalage constaté de
      31 octets) — lopdf refusait alors le PDF entier
      (`ParseError::InvalidTrailer`, « Le PDF est illisible, chiffré ou
      endommagé ») alors que le contenu était intact ; `extract_pdf_text`
      retente maintenant avec l'offset réel du mot-clé `xref` quand le
      premier chargement échoue (`repair_startxref_offset`) ; 2) sur le
      modèle de bordereau réellement produit par Cooperl (« duplicata »
      comme « bordereau simplifié »), le libellé « ENLEVEMENT DU » fait
      partie du fond de page (image), pas du texte extrait : la date
      d'enlèvement se retrouvait donc être systématiquement la date de
      facturation (qui suit « LE », elle bien présente comme texte) — la
      date d'enlèvement, elle, apparaît seule sur sa ligne juste avant le
      profil d'élevage (NAISSEUR/ENGRAISSEUR...) ; ajout d'un repli qui la
      capture avant de retomber sur « LE » ; 3) `iso_date` acceptait une
      année à deux chiffres via `%d/%m/%Y` (chrono n'exige pas 4 chiffres à
      la lecture) sans lui ajouter 2000 : chaque date d'un vrai bordereau
      Cooperl (toujours en JJ/MM/AA) était importée avec l'année 0026 au
      lieu de 2026. Les trois corrections sont couvertes par des tests
      dédiés (`repare_un_startxref_decale_comme_le_produit_ldprx`,
      `apport_repartit_deux_bons_sur_la_meme_facture`,
      `apport_prend_la_date_denlevement_pas_la_date_de_facturation`,
      `date_a_deux_chiffres_prend_le_21e_siecle`) construits à partir des
      vrais chiffres et de la vraie mise en forme observée.
- [x] Facture génétique : bien différencier facture et avoir (même
      fournisseur, même modèle de document). En creusant la demande contre
      onze vrais bordereaux Cooperl « ANIMAUX REPRODUCTEURS » fournis par
      l'éleveur (7 factures distinctes + 2 avoirs), constat plus grave que
      prévu : **l'import génétique ne fonctionnait sur aucun vrai
      document**, avoir ou facture — `parse_genetique` cherchait les
      libellés « FACTURE N° », « NET A PAYER » et « BASE H.T. », qui
      n'existent nulle part dans le texte extrait de ce modèle (les libellés
      appartiennent au fond de page image, seules les valeurs sont du vrai
      texte, comme découvert sur les bordereaux d'apport). Résultat vérifié
      avant correction : erreur « aucun montant fiable n'a été trouvé » sur
      la facture réelle la plus simple. Un ancien correctif reclassait à la
      main deux avoirs par leur référence (« 1443203 », « 1234568 ») plutôt
      que de corriger l'extraction — mais cette référence n'était elle-même
      jamais extraite (même défaut de libellé absent), rendant ce correctif
      mort depuis son écriture. Réécrit intégralement sans dépendre d'aucun
      libellé : la référence du document se lit après « Semaine N° » (seul
      repère fiable, ex. « 12.34567 » → 1234567) ; la base H.T. et le total
      T.T.C. se lisent sur l'unique ligne de synthèse TVA sans en-tête
      (« 10400,65   2 5,5%   572,04   10972,69 ») ; le signe (facture ou
      avoir) vient directement du tiret final déjà présent sur chaque nombre
      côté avoir, plus robuste que chercher le mot « AVOIR » — dont
      l'affichage en bannière a ses lettres espacées par le générateur
      (« **** A V O I R **** ») et ne correspond donc jamais à un simple
      mot ; la référence de la facture créditée (« AVOIR SUR FACTURE NO
      1234567 »), elle en toutes lettres, est récupérée et ajoutée au
      libellé (« AVOIR — 28 cochettes (sur facture 1234567) ») pour que
      facture et avoir restent visuellement et durablement reliés sans
      migration de schéma. Bug additionnel corrigé au passage : le comptage
      des animaux (`^([0-9]+)\s+COCHETTE...`) ne reconnaissait aucune ligne
      d'un avoir, où la quantité est elle-même suivie d'un tiret
      (« 27-   COCHETTE... ») — un avoir donnait donc 0 animal quelle que
      soit sa taille réelle. Vérifié contre les onze bordereaux réels (tous
      s'importent désormais, factures et avoirs) ; deux tests dédiés
      (`genetique_reconnait_une_vraie_facture`,
      `genetique_reconnait_un_vrai_avoir_et_le_relie_a_sa_facture`)
      remplacent l'ancien test qui vérifiait le mécanisme mort plutôt que le
      comportement réel.
- [x] Fusionner les variantes de « Charte Qualité Régionale » et vérifier les
      doublons similaires sur toutes les pages. Vrai bug trouvé en écrivant
      le test : `canonical_label` comparait par sous-chaîne sur un texte
      seulement mis en majuscules, donc « CHARTE QUALITE REGI » (sans
      accent) et « CHARTE QUALITÉ RÉGIONALE » (avec accents) ne
      fusionnaient pas — deux lignes distinctes au lieu d'une seule cumulée
      sur *toutes* les pages qui utilisent cette fonction partagée (imports
      PDF Cooperl/Uniporc et saisies manuelles). Corrigé par
      `strip_french_accents`, appliquée avant la comparaison. Vérifié par
      `economic_import::tests::les_10_libelles_de_plus_value_demandes_sont_reconnus`.
- [x] Reconnaître les libellés de plus-value suivants :
      `PARTICIPATION P.S.A. 0J`, `+ VALUE R.S.E.`,
      `PRIME SOLIDARITE JEUNE 5 CT`, `+ VALUE QUALIVIANDE PBE`,
      `COMPLEMENT COCHON DU DIMANC`, `+ VALUE CHARTE QUALITE REGI`,
      `+ VALUE COOPERL LPF`, `+ VALUE PORC SANS ANTIBIOTI`,
      `+ VALUE QUEUE LONGUE (RSE)`, `PARTICIPATION COUT RFID`. Déjà
      reconnus par les entrées existantes de `canonical_label` (vérifié un
      par un, pas supposé) ; ajout du test dédié ci-dessus pour éviter une
      régression silencieuse si `mappings` est modifié plus tard.
- [x] Intégrer le tableau « Cahiers des charges — valorisations » dans
      Économie et retirer sa page séparée. La page `/cahiers` n'apparaissait
      déjà plus dans la navigation (`base.html`) mais restait accessible et
      autonome par URL directe. Son contenu (paramètres des cahiers +
      valorisations réelles importées) est désormais une section de
      `/economique#cahiers` ; `/cahiers` et les actions
      `/cahiers/{id}/maj`/`supprimer` redirigent vers cette ancre pour tout
      favori existant. `templates/cahiers.html` supprimé.
- [x] Supprimer l'estimation prévisionnelle (obsolète) — déjà fait : aucune
      trace de cette fonctionnalité dans le code actuel (recherché sans
      résultat). Entrée laissée par erreur dans cette liste, corrigée ici.
- [x] Regrouper « Lier automatiquement » avec l'import Cooperl et renommer
      l'action « Importer des documents PDF ». Déjà regroupé en une seule
      action (aucun bouton « Lier automatiquement » séparé dans aucun
      template — seules des routes historiques `/economique/auto-lier` et
      `/economique/rattacher-auto` restent enregistrées sans point d'entrée
      dans l'UI, gardées pour la parité des routes Python) ; bouton renommé
      « Importer des documents PDF » (au lieu de « Analyser et lier
      automatiquement ») pour correspondre exactement à la demande.
- [x] Ajouter un modèle d'import des factures génétiques, téléchargeable.
      Traité en 2.2.52 avec le pipeline complet qui manquait — un modèle CSV
      seul, sans point d'entrée pour le consommer, aurait laissé croire à un
      import possible. `/economique/genetique/modele.csv` (en-tête construit
      à partir de la même liste de colonnes que l'analyse, donc impossible à
      désynchroniser), aperçu ligne à ligne sans écriture
      (`/economique/genetique/import`) puis application transactionnelle
      (`.../confirmer`), avec les mêmes garde-fous que les imports existants :
      empreinte SHA-256 du fichier, doublon interne, facture déjà en base,
      contrôle rejoué au moment d'écrire, affectation automatique par bande
      ensuite. Une bande inconnue n'invalide pas la ligne : la facture entre
      non affectée, comme pour un import PDF. Six tests dans
      `src/routes/genetique_import.rs`.

### Présentation et navigation
- [x] Retirer l'ancien texte générique de mise à jour (« remplacer le dossier
      de l'application ») — déjà fait : `templates/maj.html` ne contient
      plus que le texte spécifique au service Debian (dépôt d'archive
      contrôlée, script `mettre-a-jour-debian13.sh`). Recherché sans
      résultat, entrée laissée par erreur dans cette liste.
- [x] Continuer à simplifier la navigation et regrouper les pages proches
      dans des sous-menus (voir structure proposée en §5) — déjà largement
      fait : le menu (`templates/base.html`) est organisé en cinq groupes
      déroulants (Reproduction, Élevage, Pilotage, Aide, Administration)
      plutôt qu'une liste plate, avec un regroupement proche de celui
      suggéré en §5 (ex. Administration ≈ « Paramètres (utilisateurs,
      archives, journal) »). Pas de nouveau regroupement forcé pour
      coller mot à mot à la structure de référence : les pages sont déjà
      correctement classées et un remaniement cosmétique sans besoin
      identifié aurait été du bikeshedding.
- [x] Corriger l'affichage de `/* Capacity badge styles */` en toutes
      lettres sur chaque page (dont la page de connexion). Vrai bug trouvé
      dans `templates/base.html` : ce commentaire CSS était placé entre
      deux balises `<style>`, donc en dehors de tout bloc de style — le
      navigateur l'affichait comme texte brut au lieu de l'interpréter
      comme un commentaire. Déplacé à l'intérieur du bloc `<style>`
      suivant, avec lequel il va (styles des badges de capacité). Vérifié
      qu'aucune autre fuite du même genre n'existe dans les templates.
- [x] Saisie rapide : renommer « Perte porcelet » en « Perte porc » sur le
      bouton d'accès (`templates/base.html`) — changement de libellé
      uniquement, aucun changement de comportement demandé.
- [x] Page `/bandes` : édition « à la volée » de mise-bas, n° de marquage
      et site directement dans le tableau, sans ouvrir la fiche bande
      complète. Chaque ligne a son propre petit formulaire (associé via
      l'attribut HTML `form=` plutôt que des `<form>` imbriqués, invalides
      en HTML) et un bouton « Enregistrer » dédié. Stade et effectif
      restent affichés mais non éditables ici : ce sont des valeurs
      calculées (planning + truies actives), pas des colonnes de `bande` —
      les rendre éditables casserait la cohérence avec la fiche bande, qui
      les recalcule toujours à partir des mêmes données sous-jacentes.
- [x] Eau/électricité : redistribuer la consommation aux bandes selon leur
      présence, avec un tarif au relevé (daté). Le rattachement des bandes
      présentes à un relevé existait déjà (`bandes` sur `releve_compteur`,
      calculé par `present_bands` à la saisie) mais ne servait qu'à
      l'affichage, jamais à répartir un coût. Ajout d'un champ
      `prix_unitaire` par relevé (saisie manuelle et import CSV en masse) ;
      le coût de chaque période (conso × prix du relevé qui la clôture) se
      répartit à parts égales entre les bandes présentes sur cette
      période — à parts égales et non au prorata d'un effectif, car l'eau/
      l'électricité d'un site (lavage, ventilation, chauffage communs) ne
      dépend pas linéairement du nombre de têtes par bande, contrairement à
      l'aliment qui se répartit déjà naturellement par les livraisons
      rattachées à une bande. Nouvelle section « Coût redistribué aux
      bandes » sur `/energie`, cumulée par bande et par type de compteur.
      Deux fonctions pures testées (`cout_consommation`,
      `repartir_cout_par_bande`).
- [x] Mode démo : générateur rejouable produisant plus de 850 truies
      actives, engraissement mixte sur place/extérieur et 5 ans
      d'historique. Nouveau module `src/demo.rs`, appelé par le même bouton
      bascule qu'avant (`/parametres#demo`) — remplace le geste symbolique
      précédent (une bande, une truie, un événement) sans changer son
      fonctionnement pour l'éleveur : toujours un seul bouton, toujours
      retiré proprement via `demoobjet`. Choix pour rester exécutable en
      une seule transaction (~10 s en pratique, vérifié par un test bout en
      bout sur une vraie base SQLite) sans générer des dizaines de milliers
      de lignes inutiles : seules les ~7 bandes les plus récentes (actives,
      un peu plus d'un cycle de reproduction) ont de vraies truies et des
      porcs charcutiers individuels (7×125 = 875 truies actives) ; les
      bandes plus anciennes, jusqu'à 5 ans en arrière (~86 bandes au
      total), n'ont qu'une ligne `bande` avec ses agrégats de production
      (`cs_truies_mb`, `cs_nt_portee`, etc.) déjà remplis — exactement ce
      que lisent les écrans GTTT/productivité historiques, vérifié dans le
      code existant avant d'écrire le générateur plutôt que supposé.
      Engraissement : un tiers des bandes actives est confié à un
      prestataire de démonstration (`bande.engraisseur_id`, même mécanisme
      que les vrais prestataires), le reste reste sur place ; les porcs
      charcutiers portent une `destination` cohérente avec leur bande.
      Nouvelles tables tracées dans `demoobjet` (`site`, `utilisateur`,
      `porccharcutier`) en plus des trois existantes ; suppression
      symétrique mise à jour dans le bon ordre (enfants avant parents, pour
      respecter les clés étrangères). Un vrai piège de compilation trouvé
      et corrigé : `rand::thread_rng()` n'est pas `Send` et ne peut donc
      pas être conservé à travers les nombreux `.await` d'un handler axum —
      remplacé par `StdRng::from_entropy()`. Vérifié contre une vraie base
      SQLite (pas seulement en théorie) : volumes, répartition sur/hors
      site, traçabilité complète dans `demoobjet`, et suppression totale
      sans violation de contrainte.

### Avec service externe (nécessite configuration explicite de l'éleveur)
- [ ] Sauvegardes automatiques vers NAS, stockage en ligne ou messagerie.
- [ ] Synchronisation/export des échéances vers Google Calendar et Outlook.

---

## 4. Feuille de route (versions futures)

| Version | Contenu prévu |
|---|---|
| 2.3.0 | Reproduction, cycles, GTTT/GTE complets |
| 2.4.0 | Effectifs, stock, transferts et bâtiments |
| 2.5.0 | Économie, abattoir et vente directe |
| 2.6.0 | Administration, sauvegarde, mise à jour, finition des écrans |
| Hors calendrier | OCR des scans/photos, imports Excel spécialisés, imports automatiques de référentiels techniques externes, synchronisation directe Gmail/Outlook et stockage cloud (identifiants propres à chaque fournisseur), installateur graphique Windows |

---

## 5. Navigation cible (référence)

Structure proposée pour réduire le nombre de pages visibles (fonctions
secondaires dans des sous-menus) :

Accueil · Productivité · Planning · Bandes · Truies (IA/cochettes, réformes,
attente et réaffectation) · Charcutiers · Comparaison · Plan sanitaire ·
Stocks · Économie · Implantation · Entretien · Paramètres (utilisateurs,
archives, journal) · Contact.

---

## 6. État du portage Python 1.65 → Rust

- La base Python 1.65 comptait 215 routes HTTP pour environ 8 200 lignes de
  code dans son fichier principal. Le portage est une réécriture du moteur,
  pas une conversion automatique.
- Les 68 chemins historiques restés absents après l'audit du 16/08/2026 ont
  été reliés en 2.2.0 et sont couverts par `tests/route_parity.rs`. Le garde-
  fou `501 Not Implemented` ne concerne plus que les URL réellement
  inconnues.
- Dernière validation sur la sauvegarde du 16 août 2026 : intégrité SQLite
  conforme, aucune clé étrangère cassée, 51 tables comparées à la base
  réelle, requêtes principales exécutées sur une copie, aucune donnée
  personnelle incluse dans l'archive de contrôle.

### Règle de validation avant tout déploiement

1. Copie horodatée de la base réelle.
2. Migration appliquée uniquement sur la copie.
3. `cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`.
4. Tests HTTP des routes concernées avec les quatre rôles.
5. Vérification des totaux avant/après import.
6. Sauvegarde puis déploiement atomique avec rollback possible.

La base de production `/var/lib/eo-suivi/elevage.db` ne doit jamais être
utilisée pour développer ou tester une migration.

---

## 7. Déploiement et mise à jour du serveur (Debian 13)

Chemins de production (ne changent pas) :
- sources : `/opt/eo-suivi-rust-src`
- application : `/opt/eo-suivi-rust`
- base : `/var/lib/eo-suivi/elevage.db`
- sauvegardes : `/var/backups/eo-suivi-rust`
- service : `eo-suivi-rust`

La base ne doit jamais être copiée dans le dépôt source. Les versions Python
et Rust ne doivent jamais écrire simultanément dans le même fichier SQLite.

**Mise à jour recommandée** (en `root`) :

```bash
cd /opt/eo-suivi-rust-src
GIT_SSH_COMMAND='ssh -i /root/.ssh/eo-suivi-rust-github -o IdentitiesOnly=yes' \
git pull --ff-only origin main
./scripts/mettre-a-jour-debian13.sh
```

Déploiements suivants, en une seule commande :

```bash
/opt/eo-suivi-rust-src/scripts/mettre-a-jour-debian13.sh
```

Le script :
1. empêche deux mises à jour simultanées (verrou système) ;
2. refuse les modifications locales suivies par Git ;
3. récupère `main` uniquement en avance rapide ;
4. exécute `cargo check`, Clippy, les tests et la compilation release sans
   interrompre le service ;
5. crée une sauvegarde SQLite vérifiée par `PRAGMA quick_check` ;
6. conserve l'ancien binaire et l'ancienne unité systemd ;
7. remplace le binaire atomiquement, redémarre le service et contrôle la page
   de connexion ainsi que le numéro de version ;
8. restaure automatiquement l'ancienne version si l'installation ou le
   contrôle HTTP échoue.

Un échec de compilation laisse l'application en service. Un échec après
l'arrêt déclenche le retour arrière ; la sauvegarde de la base est conservée.

**Vérification manuelle :**

```bash
systemctl status eo-suivi-rust --no-pager -l
journalctl -u eo-suivi-rust -n 80 --no-pager -l -o cat
curl -fsS http://127.0.0.1:8080/login | grep -F "Version Rust 2.2.75"
```

Puis ouvrir `https://<adresse-de-votre-élevage>`.

---

## 8. Chantier — mise en conformité avec la spécification « naisseur-engraisseur évolutif »

Suivi de l'audit du 19/08/2026 comparant l'application à la spécification
complète (petit élevage familial → structure multi-sites, principe « la
complexité s'active, elle ne s'impose pas »). Chaque phase est une branche et
une PR séparée, testée (`cargo build`/`clippy`/`test`) avant fusion — pas de
gros commit unique sur une application en production.

- [x] **Phase 1 — Type d'élevage (§0bis).** Réglage `parametre.type_elevage`
      (5 profils : naisseur-engraisseur, naisseur, post-sevreur seul,
      post-sevreur-engraisseur, engraisseur seul), écran dans Paramètres,
      propagé dans la session (`SessionData::type_elevage`, rafraîchi en
      direct pour les sessions déjà ouvertes) et utilisé pour masquer les
      menus Reproduction/Charcutiers-Prestataire selon le profil actif.
      Prépare les phases suivantes (§1bis, §7 GTE adaptée).
- [x] **Phase 2 — Réception d'animaux achetés (§1bis).** Table
      `receptionachat` (date, fournisseur, n° bon de livraison, lot d'origine
      fournisseur conservé comme traçabilité, effectif, poids moyen/total,
      prix), écran `/reception` avec formulaire + historique, affectation
      directe à une salle/case (insère aussi un transfert), alerte quarantaine
      à l'arrivée (bannière tant que `quarantaine_jusqu` n'est pas dépassé).
      La réception alimente le registre de mouvements existant
      (`mouvementstock`) au lieu d'une valeur figée, et sa suppression annule
      proprement le mouvement et le transfert associés (pas d'effectif
      fantôme). Visible uniquement pour les profils qui reçoivent des achats
      (`session.recoit_achats()`).
- [x] **Phase 3 — GTE complète (§7), adaptée au type d'élevage.** Nouvel
      écran `/gte` : indice de consommation (IC, kg aliment/kg produit) par
      lot, coût alimentaire par porc produit, marge sur coût alimentaire
      (MSA), marge brute par truie et taux de renouvellement du cheptel (12
      mois glissants). Les colonnes et la section « Renouvellement » propres
      aux truies ne s'affichent que pour les profils qui en conduisent
      (`session.a_truies()`, Phase 1) — vérifié en conditions réelles en
      basculant un lot de naisseur-engraisseur à post-sevreur. 5 fonctions de
      calcul pures et testées unitairement (indice_consommation,
      cout_alimentaire_par_porc, marge_sur_cout_alimentaire,
      marge_brute_par_truie, taux_renouvellement_pct). *Complété en 2.2.52 :*
      le coût d'achat des animaux entrants (`receptionachat`, Phase 2) est
      désormais imputé au lot comme charge d'entrée. La MSA garde sa
      définition (recettes moins le seul aliment) ; une colonne « Marge après
      achat » la corrige pour les profils acheteurs et sert de base à la marge
      brute par truie. Sans réception d'achat, le coût vaut 0 et rien ne
      change pour un naisseur ou un naisseur-engraisseur. Requête isolée en
      constante `GTE_LOTS_SQL`, rejouée telle quelle par un test sur base
      SQLite en mémoire. *Reste hors périmètre :* l'indice de consommation est
      calculé sur le poids vendu, pas sur le gain de poids depuis l'entrée —
      il reste donc optimiste pour un engraisseur qui achète des animaux déjà
      lourds ; à traiter avec le poids d'entrée par lot.
- [x] **Phase 4 — Modules optionnels (§0, §2, §4).** Cases à cocher
      « Génétique avancée » (décochée par défaut) et « Prestataires externes »
      (cochée par défaut, préserve le comportement des bases existantes) dans
      Paramètres. Catalogue de lignées (`/genetique` : nom, fournisseur,
      index prolificité/croissance/IC, contrat de renouvellement) visible
      uniquement module actif. Lien « Prestataire » masqué quand le module
      est désactivé (Charcutiers/engraissement restent disponibles : seule la
      sous-traitance externe est masquée). Piège vérifié en conditions
      réelles : la page Paramètres a deux formulaires distincts postant vers
      `/parametres/maj` (type d'élevage+modules, et informations générales) —
      soumettre l'un ne doit pas réinitialiser les cases à cocher de l'autre ;
      un garde-fou (`form.contains_key("type_elevage")`) l'empêche, testé par
      soumission successive des deux formulaires. *Complété en 2.2.52 :* une
      truie se rattache à une lignée du catalogue par la colonne additive
      `truie.lignee_id` (`POST /truie/{id}/lignee`, sélecteur visible
      seulement module actif). `truie.race`, texte libre historique, est
      conservé tel quel : aucune donnée réécrite, aucun élevage obligé
      d'utiliser le catalogue. Piège vérifié en conditions réelles :
      `truie.lignee_id` étant une clé étrangère, supprimer une lignée encore
      utilisée renvoyait une erreur technique — la suppression est désormais
      refusée avec le nombre de truies concernées, et `/genetique` affiche
      cette colonne.
- [x] **Phase 5 — Capacités par étape (§0, §3).** Trois nouveaux réglages
      (`capacite_maternite`=60, `capacite_postsevrage`=300,
      `capacite_engraissement`=800, éditables comme `capacite_verraterie`
      existant dans Réglages de conduite) et une carte « Capacités par
      étape » sur le tableau de bord : occupation recalculée à partir des
      truies/porcs réellement présents dans les salles correspondantes
      (`salle.type`), jamais une valeur figée. Limitée aux phases réellement
      actives pour le type d'élevage (verraterie/maternité seulement si
      `a_truies()`, engraissement seulement si `engraisse()`) — vérifié en
      conditions réelles en plaçant une truie en maternité (occupation passe
      à 1/60) puis en basculant vers un profil post-sevreur (seul le
      post-sevrage reste affiché). *Conduite en continu / hors bande : déjà
      fonctionnellement supportée (bande_code nullable, écran « Sans bande
      active » existant) — non repris ici faute de gain identifié au-delà de
      l'existant ; à documenter comme mode nommé si un besoin utilisateur
      concret apparaît.*
- [x] **Phase 6 — Prévision d'aliment et rappels sanitaires par catégorie.**
      *Aliment* : écran `/aliment-previsions`, silos + relevés de niveau
      manuels (même principe que `compteur_energie`/`releve_compteur`
      existant) ; la consommation quotidienne se déduit par bilan de matière
      entre deux relevés et les livraisons reçues entre-temps, avec
      estimation du nombre de jours avant rupture. *Sanitaire* : les colonnes
      `cible`/`reference`/`jour`/`rappel` d'`acteprotocole` existaient déjà en
      base mais n'étaient exploitées par aucun calcul ; une section
      « Rappels » sur `/sanitaire` liste maintenant, par catégorie, les actes
      marqués « rappel » dont l'échéance (mise-bas + décalage en jours) est
      atteinte pour une bande active et pas encore réalisée, avec repère
      visuel « en retard ». Un bug réel a été trouvé et corrigé en testant en
      conditions réelles : `printf('+%d day', jour)` produisait un modificateur
      SQLite invalide (`+-14 day`) pour un décalage négatif (ex. vaccin avant
      mise-bas) ; corrigé en `printf('%+d day', jour)`. *Limite levée depuis :*
      l'historique des rappels verrats, annoncé ici comme non couvert, l'est
      par la table additive `acterealiseverrat` et la route
      `/sanitaire/fait-verrat` (voir §3, Sanitaire). Seule subsiste l'absence
      d'échéance calculée pour ces rappels, faute de date de référence par
      verrat en base.
- [x] **Phase 7 — Fiche de mise-bas au format A4 définitif (§9).** Nouvel
      écran `/bande/{id}/fiche-mise-bas`, mise en page dédiée (`@page { size:
      A4; margin: 15mm; }`) distincte du dump générique `impression.html` :
      en-tête avec nom d'élevage (paramètre `nom_elevage`), code de bande,
      date de mise-bas et site, ligne de totaux (truies, nés totaux/vifs,
      mort-nés, momifiés, sevrés), tableau détaillé par truie (même requête
      que l'export CSV existant, pour rester cohérent entre les deux formats)
      et zone de signature éleveur/vétérinaire pour l'archivage papier du
      registre d'élevage. Lien ajouté sur la fiche bande, à côté de l'export
      CSV existant. Vérifié en conditions réelles avec et sans données.

Chaque case cochée référence sa PR dans l'historique Git de ce dépôt.
