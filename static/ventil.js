/* Ventilation d'une salle sur les pages Ambiance et fiche de salle : mini,
   maxi (ou vitesse à la main) et « Maxi 24 h ». Mêmes réglages que le Plan. */
(function(){
  var blocs = Array.prototype.slice.call(document.querySelectorAll('[data-ventil]'));
  if (!blocs.length) return;
  var salles = {};
  function virgule(v){ return v == null ? '' : String(v).replace('.', ','); }
  function lire(t){
    t = t.trim().replace(',', '.');
    return /^\d+(\.\d*)?$/.test(t) ? Math.round(parseFloat(t) * 10) / 10 : NaN;
  }
  function quand(utc){
    var d = new Date(utc.replace(' ', 'T') + 'Z');
    return (d.toDateString() != new Date().toDateString() ? 'demain ' : '') + d.toLocaleTimeString('fr-FR', {hour:'2-digit', minute:'2-digit'});
  }
  function signe(v){ return (v > 0 ? '+' : '') + Math.round(v) + ' %'; }
  function champ(cle, titre, v){
    return '<div class="vc-champ"><span>' + titre + '</span><div class="vc-pas">' +
      '<button type="button" data-delta="-5" aria-label="Diminuer">−</button>' +
      '<input type="text" inputmode="decimal" autocomplete="off" data-cle="' + cle + '" value="' + virgule(v) + '" placeholder="?" aria-label="' + titre + '">' +
      '<button type="button" data-delta="5" aria-label="Augmenter">+</button></div></div>';
  }
  function dessiner(bloc){
    var s = salles[bloc.dataset.ventil], h = '';
    var reglable = s && s.configuree && s.actif, manuel = s && !s.actif && s.variateur_manuel;
    if (reglable && s.vise_ventil_min != null)
      h += '<div class="vc-champs">' + champ('mini', 'Ventilation mini (%)', s.vise_ventil_min) + champ('maxi', 'Ventilation maxi (%)', s.vise_ventil_max) + '</div>';
    else if (manuel)
      h += '<div class="vc-champs">' + champ('ventil_manuel', 'Ventilation à la main (%)', s.ventil_manuel) + '</div>';
    if (s && s.maxi_possible) {
      var f = s.forcage;
      h += '<button type="button" class="vc-maxi' + (f ? ' actif' : '') + '" data-maxi="' + (f ? 0 : 1) + '">' + (f ? '💨 Arrêter' : '💨 Ventilation maxi 24 h') + '</button>';
      if (f) h += '<p class="vc-note">' + (f.pct >= 100 ? 'Maxi' : Math.round(f.pct) + ' %') + ' jusqu\'à ' + quand(f.fin_utc) + '</p>';
    }
    var eMin = s && s.courbe_ecart_ventil, eMax = s && s.courbe_ecart_maxi;
    if (reglable && s.suit_courbe && (eMin || eMax))
      h += '<p class="vc-note">Par rapport à la courbe : ' + [eMin ? 'mini ' + signe(eMin) : '', eMax ? 'maxi ' + signe(eMax) : ''].filter(Boolean).join(', ') +
        ' <button type="button" class="vc-raz" data-raz="ventil">↺ Courbe seule</button></p>';
    bloc.hidden = !h;
    bloc.innerHTML = h ? h + '<p class="vc-message" role="status"></p>' : '';
  }
  function message(bloc, texte, erreur){
    var m = bloc.querySelector('.vc-message');
    if (m) { m.textContent = texte; m.className = 'vc-message' + (erreur ? ' erreur' : ''); }
  }
  function charger(bloc){
    return fetch('/ambiance/plan/etat.json', {credentials:'same-origin'}).then(function(r){ return r.json(); }).then(function(j){
      (j.salles || []).forEach(function(s){ salles[s.id] = s; });
      (bloc ? [bloc] : blocs).forEach(dessiner);
    }).catch(function(){});
  }
  function envoyer(bloc, donnees){
    var p = new URLSearchParams(); p.set('csrf_token', bloc.dataset.csrf);
    Object.keys(donnees).forEach(function(k){ p.set(k, donnees[k]); });
    return fetch('/ambiance/plan/salle/' + bloc.dataset.ventil + '/reglage', {method:'POST', body:p, credentials:'same-origin',
        headers:{'Content-Type':'application/x-www-form-urlencoded'}})
      .then(function(r){
        if (r.ok) return;
        return r.text().then(function(t){
          var d = document.createElement('div'); d.innerHTML = t;
          var m = d.querySelector('main .card, main p, .card p'); throw new Error((m ? m.textContent : d.textContent).trim().slice(0, 200) || ('Erreur ' + r.status));
        });
      });
  }
  // Le formulaire de la salle garde les mêmes valeurs : sinon « Enregistrer »
  // remettrait les anciennes.
  function reporter(bloc){
    var s = salles[bloc.dataset.ventil], zone = bloc.closest('section');
    if (!s || !zone || s.suit_courbe) return;
    [['ventil_min', s.vise_ventil_min], ['ventil_max', s.vise_ventil_max]].forEach(function(c){
      var i = zone.querySelector('input[name=' + c[0] + ']');
      if (i && c[1] != null) i.value = c[1];
    });
  }
  // Applique une valeur choisie ; le mini ne dépasse pas le maxi, l'autre suit.
  function regler(bloc, cle, n){
    var entree = bloc.querySelector('[data-cle="' + cle + '"]');
    if (isNaN(n) || n < 0 || n > 100) {
      entree.value = entree.defaultValue;
      message(bloc, isNaN(n) ? 'Nombre non reconnu' : 'La ventilation reste entre 0 et 100 %', true); return;
    }
    if (cle == 'ventil_manuel' && n == 0 && !confirm('Arrêter le ventilateur ?')) { entree.value = entree.defaultValue; return; }
    var donnees = {}; donnees[cle] = n;
    entree.value = entree.defaultValue = virgule(n);
    var autre = bloc.querySelector('[data-cle="' + (cle == 'mini' ? 'maxi' : cle == 'maxi' ? 'mini' : '-') + '"]');
    if (autre && (cle == 'mini' ? n > lire(autre.value) : n < lire(autre.value))) autre.value = autre.defaultValue = virgule(n);
    message(bloc, '…');
    envoyer(bloc, donnees).then(function(){
      return charger().then(function(){
        reporter(bloc);
        message(bloc, cle == 'ventil_manuel' ? 'Envoyé au ventilateur' : 'Enregistré — appliqué au prochain cycle');
      });
    }).catch(function(e){ charger().then(function(){ message(bloc, e.message, true); }); });
  }
  blocs.forEach(function(bloc){
    var attente = {};
    bloc.addEventListener('click', function(ev){
      var b = ev.target.closest('button'); if (!b) return;
      var s = salles[bloc.dataset.ventil];
      if (b.dataset.delta) {
        var entree = b.parentNode.querySelector('input'), cle = entree.dataset.cle, v = lire(entree.value);
        if (isNaN(v)) v = s.ventil_min != null ? s.ventil_min : 20;
        var n = Math.min(100, Math.max(0, Math.round((v + Number(b.dataset.delta)) * 10) / 10));
        // Les appuis rapprochés partent en un seul envoi.
        entree.value = virgule(n); clearTimeout(attente[cle]);
        attente[cle] = setTimeout(function(){ delete attente[cle]; regler(bloc, cle, n); }, 700);
      } else if (b.dataset.maxi) {
        var marche = b.dataset.maxi == '1';
        if (marche && !confirm('Ventilation à 100 % dans ' + s.nom + ' pendant 24 h ?')) return;
        b.disabled = true;
        // La page se recharge pour mettre à jour son bandeau « Forcé ».
        envoyer(bloc, {maxi24: marche ? 1 : 0}).then(function(){ location.reload(); })
          .catch(function(e){ b.disabled = false; message(bloc, e.message, true); });
      } else if (b.dataset.raz) {
        envoyer(bloc, {raz: 'ventil'}).then(function(){ return charger().then(function(){ reporter(bloc); }); })
          .catch(function(e){ message(bloc, e.message, true); });
      }
    });
    bloc.addEventListener('change', function(ev){ var c = ev.target; if (c.dataset.cle) regler(bloc, c.dataset.cle, lire(c.value)); });
    bloc.addEventListener('keydown', function(ev){ if (ev.key == 'Enter' && ev.target.dataset.cle) { ev.preventDefault(); ev.target.blur(); } });
    bloc.addEventListener('focusin', function(ev){ var c = ev.target; if (c.dataset.cle) setTimeout(function(){ c.select(); }, 0); });
  });
  charger();
})();
