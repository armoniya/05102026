"""Canlı deneme adımı: banka cevaplarının (89/1 cevabı) gerçek görüntüleyicide açılması. Ek kalıbı başına bir cevap
seçilir; ana evrakı ve ekleri (xml hariç) açılır; ağ yanıtı ile ekrandaki sonuç yazdırılır.

Kişi adı yazdırmaz: gönderen yalnız banka cevaplarında okunur (kurum adı), ek adı yerine uzantı yazılır.
UYAP isteği: açılan belge başına 1 (beş kalıpta en çok ~17).

Kullanım (önce `canli_kart.py ac …` ile kart açık olmalı):
  python araclar/canli_kart.py adim <klasör> araclar/canli_kep_eki.py [atlanacak kalıp…]      ör. eml+html

Beklenen (29.11.2026 düzeltmesinden sonra): her kalıpta ana evrak ya da eklerinden biri "PDF çizildi" olmalı; ana evrakı
KEP kabuğu olan kalıplarda (eml+eyp, eml+pdf, eml+pdf+xml, eml+eyp+pdf) ANA EVRAKIN KENDİSİ PDF olarak açılmalı.
UYAP evrakı iki yerde gösterir: türde 25'ten az evrak varsa ağaçta düğüm, çoksa "Alt Evrakları Göster" panelinde
(panel yolu 29.11.2026'da canlıda denendi; ağaç yolu yazıldı, henüz denenmedi)."""
import json, time

LISTE = r"""() => {
  const tv = document.querySelector('.dosya-sorgula-popup .evrak-treeview');
  if (!tv) return null;
  const a = Object.keys(tv).find(k => k.indexOf('__reactFiber') === 0);
  let f = a ? tv[a] : null, items = null;
  for (let i = 0; f && i < 20; i++, f = f.return) {
    const p = f.memoizedProps; const v = p && (p.items || p.dataSource);
    if (Array.isArray(v) && v.length && v[0] && typeof v[0].id === 'string') { items = v; break; }
  }
  if (!items) return null;
  const uz = k => ((String(k && k.ekTuru || '').match(/\.([A-Za-z0-9]{2,5})\s*$/) || [])[1] || '').toLowerCase();
  const banka = e => String(e.gonderenYerKisi || '').replace(/^Tebligat Yapılacak 3\. Taraf\s*/, '').trim().slice(0, 40);
  const cevap = e => String(e && e.tur || '').indexOf('Cevab') >= 0;
  const out = [];
  (function gez(dizi, yol) {
    dizi.forEach(x => {
      const y = yol.concat([x.id]);
      // "Son 20 Evrak" kökü (1_2) atlanır: aynı evrak "Tüm Evrak" altında da vardır.
      if (y[0] === '1_2') return;
      if (x.isAltEvrakPanelTrigger && cevap((x.tumAltEvraklar || [])[0]))
        (x.tumAltEvraklar || []).forEach((e, i) => out.push({panel: x.id, yol: y, i: i, gonderen: banka(e), uzlar: (e.ekEvrakListesi || []).map(uz)}));
      else if (x.evrak && !x.isEkEvrak && cevap(x.evrak))
        out.push({id: x.id, yol: y, gonderen: banka(x.evrak), uzlar: (x.items || []).map(k => uz(k.evrak)), ekler: (x.items || []).map(k => k.id)});
      if (x.items) gez(x.items, y);
    });
  })(items, []);
  return out;
}"""

PANEL = r"""() => {
  const p = document.querySelector('.dosya-sorgula-popup .ek-evrak-bottom-sheet');
  if (!p) return null;
  return {baslik: (p.querySelector('.ek-evrak-bottom-sheet__title') || {}).textContent || '',
          uzlar: Array.from(p.querySelectorAll('.ek-evrak-bottom-sheet__item .ek-evrak-bottom-sheet__select')).map(x => ((x.textContent.match(/\.([A-Za-z0-9]{2,5})\s*$/) || [])[1] || '').toLowerCase()),
          geri: !!p.querySelector('.ek-evrak-bottom-sheet__back-button')};
}"""

KOK = '.dosya-sorgula-popup '


def satir(page, kimlik):
    return page.locator(KOK + '.evrak-treeview [data-item-id="%s"] > .dx-treeview-item' % kimlik).first


def yolu_ac(page, yol):
    """Ağaçta üst düğümleri açar (UYAP ağacında ok yok; satıra tıklamak açar)."""
    for ust in yol:
        acik = page.evaluate("(id) => { const li = document.querySelector('.dosya-sorgula-popup .evrak-treeview [data-item-id=\"' + CSS.escape(id) + '\"]'); return li ? li.getAttribute('aria-expanded') : null; }", ust)
        if acik is None:
            return False
        if acik != "true":
            s = satir(page, ust)
            s.scroll_into_view_if_needed(timeout=5000)
            s.click(timeout=8000)
            page.wait_for_timeout(800)
    return True


def calis(page, y):
    liste = page.evaluate(LISTE)
    if not liste:
        print("Evrak ağacı okunamadı ya da dosyada banka cevabı yok.")
        return
    kaliplar = {}
    for e in liste:
        kaliplar.setdefault("+".join(sorted(e["uzlar"])), []).append(e)
    print("banka cevabı:", len(liste), "| ek kalıpları:", {k: len(v) for k, v in kaliplar.items()})
    for k, v in kaliplar.items():
        if not k or k in y.argv:
            continue
        e = next((x for x in v if "panel" not in x), None) or next((x for x in v if x["i"] < 25), None)
        if not e:
            print("==", k, ": ilk panel sayfasında örnek yok")
            continue
        print("==", k, "|", e["gonderen"], "|", "panel" if "panel" in e else "ağaç")
        if "panel" in e:
            pn = page.evaluate(PANEL)
            if pn and pn["geri"]:
                page.locator(KOK + '.ek-evrak-bottom-sheet__back-button').first.click(timeout=8000)
                page.wait_for_timeout(1000)
                pn = page.evaluate(PANEL)
            if not pn or pn["baslik"] != "Alt Evrak Listesi":
                if not yolu_ac(page, e["yol"][:-1]):
                    print("   ağaç yolu açılamadı")
                    continue
                t = satir(page, e["panel"])
                t.scroll_into_view_if_needed(timeout=5000)
                t.click(timeout=8000)
                page.wait_for_timeout(1500)
            oge = KOK + '.ek-evrak-bottom-sheet__item:nth-child(%d)' % (e["i"] + 1)
            print("   ana evrak :", y.ozet(y.belge_tikla(page.locator(oge + ' .ek-evrak-bottom-sheet__select').first)))
            page.locator(oge + ' .ek-evrak-bottom-sheet__meta-button').first.click(timeout=8000)
            page.wait_for_timeout(1200)
            pe = page.evaluate(PANEL)
            if not pe or pe["baslik"] != "Ek Evrak Listesi":
                print("   ek paneli açılmadı")
                continue
            for n, uz in enumerate(pe["uzlar"]):
                if uz != "xml":
                    print("   .%-5s eki:" % uz, y.ozet(y.belge_tikla(page.locator(KOK + '.ek-evrak-bottom-sheet__item:nth-child(%d) .ek-evrak-bottom-sheet__select' % (n + 1)).first)))
        else:
            if not yolu_ac(page, e["yol"][:-1]):
                print("   ağaç yolu açılamadı")
                continue
            s = satir(page, e["id"])
            s.scroll_into_view_if_needed(timeout=5000)
            print("   ana evrak :", y.ozet(y.belge_tikla(s)))
            for kimlik, uz in zip(e["ekler"], e["uzlar"]):
                if uz != "xml" and satir(page, kimlik).count():
                    print("   .%-5s eki:" % uz, y.ozet(y.belge_tikla(satir(page, kimlik))))
