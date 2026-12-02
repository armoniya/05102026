"""Canlı deneme adımı: dosyadaki "Aracı Kişi Kurum" (rol 71) tarafları; maaş haczinde maaş veren kurum bunlardan seçilir.
Salt okuma: dosya kimliği 0–1 + 1 istek. Kurum adları yalnız işverenle eşleşme sonucu olarak yazılır (evet / hayır).
Kullanım: python araclar/canli_kart.py adim <klasör> araclar/canli_maas_araci.py <birimId> <dosyaNo> <işveren anahtar sözcüğü>
"""
import json, os

OLC = r"""async (a) => {
  const t = await window.__uyapTazeKart({birimId: a.birim, dosyaNo: a.no, dosyaDurumKod: 0, birimTuru3: ''});
  if (!t || !t.dosyaId) return {hata: 'dosya bulunamadı'};
  const r = await fetch('getDosyaTarafListesiWithTarafRol.ajx', {method: 'POST', credentials: 'same-origin',
    headers: {'Content-Type': 'application/json; charset=UTF-8', 'Accept': 'application/json, text/plain, */*'},
    body: JSON.stringify({dosyaId: t.dosyaId, islemTuru: 71})});
  const x = await r.text();
  try { return {durum: r.status, v: JSON.parse(x)}; } catch (e) { return {durum: r.status, ham: x.slice(0, 300)}; }
}"""


def calis(page, y):
    o = page.evaluate(OLC, {"birim": y.argv[0], "no": y.argv[1]})
    json.dump(o, open(os.path.join(y.cikti, "araci.json"), "w", encoding="utf-8"), ensure_ascii=False, indent=1)
    v = o.get("v")
    print("HTTP", o.get("durum"), "adet", len(v) if isinstance(v, list) else o.get("ham") or v)
    if isinstance(v, list) and v:
        print("alanlar:", sorted(v[0].keys()) if isinstance(v[0], dict) else type(v[0]).__name__)
        sozcuk = y.argv[2].upper() if len(y.argv) > 2 else ""
        for x in v:
            print("  işverenle eşleşiyor mu:", bool(sozcuk) and sozcuk in str(x.get("tarafAdi", "")).upper(), "| kimlik var:", bool(x.get("guncelKisiKurumId")))
