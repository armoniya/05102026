"""Canlı deneme adımı: maaş haczi talebinin salt okuma ölçümü (30.11.2026). İmza ve gönderim YOK.

Açık kartın dosyasında: haciz talep türleri (getPortalAvukatTalepList islemTuru haciz), maaş haczi seçenekleri
(getMaasHacziParams_brd), dosyanın tarafları rolleriyle (getDosyaTarafListesiWithTarafRol), borçlu listesi
(dosya_borclu_list). Ayrıca portalın betiği (main.js) önbellekten kaydedilir: taraf ekleme ve ödeme adımları oradan okunur.
UYAP isteği: dosya kimliği 0–1 + 4 okuma + main.js (statik).

Kişi adı yazdırmaz; tam yanıtlar <klasör>/olcum.json'a yazılır (depo dışında tutun).
Kullanım: python araclar/canli_kart.py adim <klasör> araclar/canli_maas_olcum.py <birimId> <dosyaNo>
"""
import json, os

OLC = r"""async (a) => {
  const t = await window.__uyapTazeKart({birimId: a.birim, dosyaNo: a.no, dosyaDurumKod: 0, birimTuru3: ''});
  if (!t || !t.dosyaId) return {hata: 'dosya bulunamadı'};
  const post = async (uc, govde) => {
    const r = await fetch(uc, {method: 'POST', credentials: 'same-origin',
      headers: {'Content-Type': 'application/json; charset=UTF-8', 'Accept': 'application/json, text/plain, */*'}, body: JSON.stringify(govde)});
    const x = await r.text();
    try { return {durum: r.status, v: JSON.parse(x)}; } catch (e) { return {durum: r.status, ham: x.slice(0, 400)}; }
  };
  const out = {dosyaId: t.dosyaId};
  out.turler = await post('getPortalAvukatTalepList.ajx', {dosyaId: t.dosyaId, islemTuru: 'haciz'});
  out.maas = await post('getMaasHacziParams_brd.ajx', {});
  out.taraflar = await post('getDosyaTarafListesiWithTarafRol.ajx', {dosyaId: t.dosyaId});
  out.borclular = await post('dosya_borclu_list.ajx', {dosyaId: t.dosyaId});
  const s = Array.from(document.scripts).map(x => x.src).filter(x => /main[^/]*\.js/.test(x));
  out.betikler = s;
  if (s.length) { try { const r = await fetch(s[0], {cache: 'force-cache'}); out.main = await r.text(); } catch (e) { out.main_hata = String(e); } }
  return out;
}"""


def yapi(v, derinlik=0):
    """Değerlerin yerine tür (ad / kimlik yazdırmamak için)."""
    if isinstance(v, dict):
        return {k: yapi(x, derinlik + 1) for k, x in list(v.items())[:60]} if derinlik < 3 else "{…}"
    if isinstance(v, list):
        return [yapi(v[0], derinlik + 1), "×%d" % len(v)] if v else []
    return type(v).__name__


def calis(page, y):
    birim, no = y.argv[0], y.argv[1]
    o = page.evaluate(OLC, {"birim": birim, "no": no})
    main = o.pop("main", None)
    if main:
        open(os.path.join(y.cikti, "main.js"), "w", encoding="utf-8").write(main)
    json.dump(o, open(os.path.join(y.cikti, "olcum.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    if o.get("hata"):
        print("HATA:", o["hata"])
        return
    print("main.js:", len(main or ""), "harf", o.get("betikler"))
    t = o["turler"]
    print("talep türleri: HTTP", t.get("durum"))
    for x in (t.get("v") or []) if isinstance(t.get("v"), list) else []:
        print("  kod", x.get("talepKodu"), "|", x.get("talepAdi"), "| masraf", x.get("talepMasrafi"), "|", x.get("className"), "| posta", x.get("postaMasrafId"))
    if not isinstance(t.get("v"), list):
        print("  ", t.get("ham") or t.get("v"))
    m = o["maas"]
    print("maaş seçenekleri: HTTP", m.get("durum"), json.dumps(m.get("v"), ensure_ascii=False)[:600] if m.get("v") is not None else m.get("ham"))
    tr = o["taraflar"]
    v = tr.get("v")
    print("taraflar: HTTP", tr.get("durum"), "yapı:", json.dumps(yapi(v), ensure_ascii=False)[:900] if v is not None else tr.get("ham"))
    if isinstance(v, list):
        for x in v:
            if isinstance(x, dict):
                print("  rol:", x.get("rolAdi") or x.get("tarafRolu") or x.get("rol"), "| tür:", x.get("kisiKurum") or x.get("tip"), "| kimlik var:", bool(x.get("kisiKurumId")))
    b = o["borclular"]
    print("borçlular: HTTP", b.get("durum"), "adet", len(b.get("v") or []) if isinstance(b.get("v"), list) else b.get("ham"),
          "yapı:", json.dumps(yapi((b.get("v") or [None])[0]) if isinstance(b.get("v"), list) and b.get("v") else None, ensure_ascii=False)[:500])
