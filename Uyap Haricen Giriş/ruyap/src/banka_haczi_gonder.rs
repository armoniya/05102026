//! Banka haczi talebi gönderimi (01.12.2026; dosya penceresi → Ne oldu → Sorgu sonuçları → "Bankalara haciz gönder").
//! Tek dosya işinin adımı (`"banka_haczi": {bag, bankalar: [UYAP banka kimliği …], onizleme}`). Haciz gitmemiş bütün
//! bankalar TEK talepte (kullanıcı kararı 01.12.2026; onay kutusunda istenmeyen bankanın işareti kaldırılır).
//!
//! UYAP (portalın "Banka Haciz Talebi" bileşeni, talepKodu 4; paket 27.11.2026 ve not `borclu-sorgu-kesif` 28.11 ölçümü):
//!   1. `dosya_borclu_list` → borçlunun kişi / kurum kimliği (kurum mu, kişi mi).
//!   2. `getPortalAvukatTalepList {islemTuru:"haciz"}` → "Banka Haczi Talebi" (talepKodu 4, grup 0, banka başına masraf
//!      `talepMasrafi`, canlıda 28,70 TL). Listede yoksa dosya durumu izin vermiyor: engel.
//!   3. `getBankaHacziParams_brd {}` → [bankalar {ilgili, ilgiliKisiIlkKisiKurumId}, hesap türleri {kod, aciklama, tktId},
//!      evrak seçenekleri {name, value: MZK | IHB | IHB_2 | IHB_3}, hariç tipleri {name, value: MAAS | BELEDIYE}].
//!   4. (Ayarda "diğer borçlular" açıksa) `getTakibiKesinlesenBorcluListesi_brd {dosyaId}` → asıl borçlu dışındakiler.
//!   5. `getIcraTalepEvrakHazirla.uyap` (UDF) → metin denetimi → (önizlemede burada durur) → e-imza →
//!      `avukatIcraTalepEvrakiGonder.ajx` (maaş haczindeki alanlar; tutar = banka sayısı × masraf, e-barobirlik kart).
//! Talep satırı portaldaki gibi: bütün hesap türleri, evrak ayardan (89/1 ihbarname ya da müzekkere), hariç tipi portalın
//! kendi kuralıyla (kişi borçluda MAAS, kurumda BELEDIYE), doğmuş ve doğacak hak ve alacaklar dahil (ayarın sabit kuralı).
//! Her gönderim denemesi `haciz_talebi_gonderim`e yazılır (kalem 'banka', konu_anahtari: bankaların anahtarları virgülle).
//! Önizleme yazılmaz (UYAP'ta bir şey değişmez). Gönderim (yazma) yeniden denenmez.

use serde_json::{json, Value};

use crate::borclu_sorgu::BANKA_PARAMS;
use crate::icra_guncelle::{dosya_istegi_at, kimlik_bayat_mi, kimlik_yenile, vt, Tarama, Uyap, AG_ONEKI, BORCLU_LISTESI};
use crate::icra_haciz_varlik::banka_anahtari;
use crate::icra_kesinlestirme::{eslesir, html_temizle, kisalt, kisi_kurum_id, neden, udf_mu, BizimBorclu, TALEP_GONDER, TALEP_HAZIRLA, TALEP_LISTESI};
use crate::icra_tebligat as teb;
use crate::maas_haczi_gonder::{gonderim_alanlari, masraf, tutar_metni, Sonuc};

pub const BANKA_TALEP_KODU: i64 = 4;
pub const KESINLESEN_BORCLULAR: &str = "getTakibiKesinlesenBorcluListesi_brd.ajx";

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// İstek: borçlu (dosya_taraf kimliği), UYAP banka kimlikleri (`uyap_banka.id` = ilgiliKisiIlkKisiKurumId) ve / veya banka
/// anahtarları (`icra_haciz_varlik::banka_anahtari`), önizleme mi. Anahtar, UYAP'ın banka haczi listesindeki adın
/// anahtarıyla eşlenir (02.12.2026: canlıda banka sorgusu EFT kodu vermediği için UYAP kimliği hiç bulunamıyordu).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BankaIstegi {
    pub bag: i64,
    pub bankalar: Vec<i64>,
    pub anahtarlar: Vec<String>,
    pub onizleme: bool,
}

pub fn istek_coz(v: &Value) -> Result<Option<BankaIstegi>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let bag = v["bag"].as_i64().filter(|b| *b > 0).ok_or("Banka haczi: borçlu seçilmedi.")?;
    let mut bankalar: Vec<i64> = v["bankalar"].as_array().map(|a| a.iter().filter_map(Value::as_i64).filter(|x| *x > 0).collect()).unwrap_or_default();
    bankalar.sort_unstable();
    bankalar.dedup();
    let mut anahtarlar: Vec<String> =
        v["anahtarlar"].as_array().map(|a| a.iter().filter_map(Value::as_str).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()).unwrap_or_default();
    anahtarlar.sort_unstable();
    anahtarlar.dedup();
    let n = bankalar.len() + anahtarlar.len();
    if n == 0 || n > 40 {
        return Err("Banka haczi: banka seçilmedi.".into());
    }
    Ok(Some(BankaIstegi { bag, bankalar, anahtarlar, onizleme: v["onizleme"].as_bool().unwrap_or(false) }))
}

/// `getBankaHacziParams` yanıtının dört listesi.
#[derive(Debug, Clone, Default)]
pub struct Parametreler {
    pub bankalar: Vec<Value>,
    pub hesaplar: Vec<Value>,
    pub evraklar: Vec<Value>,
    pub haricler: Vec<Value>,
}

pub fn parametreler(v: &Option<Value>) -> Option<Parametreler> {
    let a = v.as_ref()?.as_array()?;
    let l = |i: usize| a.get(i).and_then(Value::as_array).cloned().unwrap_or_default();
    let p = Parametreler { bankalar: l(0), hesaplar: l(1), evraklar: l(2), haricler: l(3) };
    (!p.bankalar.is_empty() && !p.hesaplar.is_empty()).then_some(p)
}

fn kimlik(v: &Value) -> Option<i64> {
    v.as_i64().or_else(|| v.as_str().and_then(|s| s.trim().parse().ok()))
}

/// Borçlu UYAP kaydında kurum mu (kurum alt nesnesi var).
pub fn kurum_mu(r: &Value) -> bool {
    ["kurumDVO", "kurumTumDVO"].iter().any(|k| r[*k].is_object()) || r["kisiKurumBilgileriDVO"]["kurumDVO"].is_object()
}

/// Portalın talep satırı ("Talep Ekle"). `secili`: seçilen bankalar (UYAP listesindeki nesneler); `evrak`: IHB | MZK;
/// `kurum`: borçlu kurum mu (hariç tipi); `diger`: kesinleşmiş diğer borçluların kimlikleri. Hata: parametrede eksik.
pub fn talep_satiri(tur: &Value, p: &Parametreler, secili: &[&Value], evrak: &str, kurum: bool, diger: &[i64]) -> Result<Value, String> {
    let ev = p.evraklar.iter().find(|x| teb::metin(x, "value") == evrak).ok_or_else(|| format!("UYAP'ın evrak seçeneklerinde {evrak} yok"))?;
    let haric_kod = if kurum { "BELEDIYE" } else { "MAAS" };
    let hr = p.haricler.iter().find(|x| teb::metin(x, "value") == haric_kod).ok_or_else(|| format!("UYAP'ın hariç tutma seçeneklerinde {haric_kod} yok"))?;
    let birlestir = |l: &[&Value], a: &str, ayrac: &str| l.iter().map(|x| match &x[a] { Value::String(s) => s.clone(), v => v.to_string() }).collect::<Vec<_>>().join(ayrac);
    let hesaplar: Vec<&Value> = p.hesaplar.iter().collect();
    let birim = masraf(tur);
    let mut r = tur.clone();
    r["tarafList"] = json!(diger.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
    r["bankaListStr"] = json!(birlestir(secili, "ilgili", ", "));
    r["bankaList"] = json!(birlestir(secili, "ilgiliKisiIlkKisiKurumId", ","));
    r["hesapList"] = json!(birlestir(&hesaplar, "tktId", ","));
    r["hesapListStr"] = json!(birlestir(&hesaplar, "aciklama", ", "));
    r["evrakAdi"] = json!(evrak);
    r["evrakAdiSTR"] = ev["name"].clone();
    r["haricAdi"] = json!(haric_kod);
    r["haricAdiSTR"] = hr["name"].clone();
    r["masraf"] = json!(((secili.len() as f64) * birim * 100.0).round() / 100.0);
    r["dogmusDogacakAlacaklar"] = json!(true);
    r["dogmusDogacakAlacaklarSTR"] = json!("Doğmuş/Doğacak Hak ve Alacaklarına");
    r["fields"] = json!([{"id": "bankaListStr", "title": "Banka Listesi"}, {"id": "hesapListStr", "title": "Hesap Listesi"},
        {"id": "evrakAdiSTR", "title": "Evrak"}, {"id": "haricAdiSTR", "title": "Haciz"}, {"id": "dogmusDogacakAlacaklarSTR", "title": "Alacak Kapsamı"}]);
    r["id"] = json!(0);
    Ok(r)
}

/// Hazırlanan evrak metni banka haczi talebi mi (banka + 89/1 ihbarname ya da müzekkere).
pub fn metin_uygun(metin: &str, evrak: &str) -> bool {
    let m = teb::tr_kucuk(metin);
    let evrak_var = if evrak == "MZK" { m.contains("muzekkere") || m.contains("müzekkere") } else { m.contains("89/1") || m.contains("ihbarname") };
    m.contains("banka") && evrak_var
}

// ── Veritabanı ───────────────────────────────────────────────────────────────────────────────────

fn bilgiler_oku<C: postgres::GenericClient>(c: &mut C, dosya: i64, ist: &BankaIstegi) -> Result<(BizimBorclu, String, String, bool), String> {
    let borclu = crate::icra_kesinlestirme::dosya_borclulari(c, dosya)?.into_iter().find(|b| b.bag == ist.bag).ok_or("Borçlu bu dosyada bulunamadı.")?;
    let dosya_no: String = c.query_one("SELECT dosya_no FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.get(0);
    let ayar = crate::borclu_sorgu::haciz_ayarlari(c)?;
    Ok((borclu, dosya_no, teb::metin(&ayar, "banka_evrak"), ayar["diger_borclular"].as_bool().unwrap_or(false)))
}

/// Bu dosyada programdan bankalara gönderilmiş talepler: (borçlu bağı, banka anahtarları, gün, sonuç). Banka satırı için.
pub fn son_gonderimler<C: postgres::GenericClient>(c: &mut C, dosya: i64) -> Result<Vec<(i64, Vec<String>, String, String)>, String> {
    Ok(c
        .query(
            "SELECT coalesce(dosyataraf_id, 0), konu_anahtari, to_char(zaman AT TIME ZONE 'Europe/Istanbul', 'YYYY-MM-DD'), sonuc
               FROM haciz_talebi_gonderim WHERE dosya_id = $1 AND kalem = 'banka' ORDER BY zaman DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|r| (r.get(0), r.get::<_, String>(1).split(',').map(str::to_string).filter(|s| !s.is_empty()).collect(), r.get(2), r.get(3)))
        .collect())
}

// ── UYAP adımları ────────────────────────────────────────────────────────────────────────────────

/// Döner: (sonuç, seçilen bankaların adları, tutar, önizleme metni). Dış hata: ağ (okumada), iptal, e-imza.
#[allow(clippy::too_many_arguments)]
async fn gonder<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    dosya_no: &str,
    borclu: &BizimBorclu,
    ist: &BankaIstegi,
    evrak: &str,
    diger_ayari: bool,
) -> Result<(Sonuc, Vec<String>, Option<f64>, String), String> {
    use Sonuc::*;
    let bos = |s: Sonuc| Ok((s, Vec::new(), None, String::new()));
    // 1) Borçlunun UYAP kimliği.
    t.mesaj_yaz(format!("{}: borçlu listesi alınıyor…", borclu.ad));
    let liste = match dosya_istegi_at(t, u, BORCLU_LISTESI, dosya, uyap_id, json!({})).await? {
        Some(Value::Array(a)) => a,
        v => return bos(Red(format!("UYAP borçlu listesi alınamadı ({})", neden(&v)))),
    };
    let adaylar: Vec<&Value> = liste.iter().filter(|r| r.is_object() && eslesir(borclu, r)).collect();
    let (kkid, kurum) = match adaylar.as_slice() {
        [r] => match kisi_kurum_id(r) {
            Some(k) => (k, kurum_mu(r)),
            None => return bos(Engel("UYAP borçlu kaydında kişi / kurum kimliği yok".into())),
        },
        [] => return bos(Engel("borçlu UYAP'ın borçlu listesinde eşleşmedi".into())),
        _ => return bos(Engel("UYAP'ın borçlu listesinde bu borçluya birden çok kayıt uyuyor".into())),
    };
    // 2) Talep türü.
    let v = dosya_istegi_at(t, u, TALEP_LISTESI, dosya, uyap_id, json!({"islemTuru": "haciz"})).await?;
    let tur = match &v {
        Some(Value::Array(a)) => a.iter().find(|x| x["talepKodu"].as_i64() == Some(BANKA_TALEP_KODU)).cloned(),
        _ => return bos(Red(format!("UYAP haciz talep türleri alınamadı ({})", neden(&v)))),
    };
    let Some(tur) = tur else {
        return bos(Engel("UYAP'ın haciz talep listesinde “Banka Haczi Talebi” yok (dosya durumu izin vermiyor)".into()));
    };
    // 3) Banka listesi, hesap türleri, evrak ve hariç seçenekleri.
    t.mesaj_yaz(format!("{}: UYAP'ın banka listesi alınıyor…", borclu.ad));
    let Some(p) = parametreler(&u.post(BANKA_PARAMS, json!({})).await?) else {
        return bos(Red("UYAP'ın banka haczi seçenekleri alınamadı".into()));
    };
    let mut secili: Vec<&Value> = p.bankalar.iter().filter(|b| kimlik(&b["ilgiliKisiIlkKisiKurumId"]).is_some_and(|k| ist.bankalar.contains(&k))).collect();
    let mut eksik = ist.bankalar.len() - secili.len();
    let mut coklu: Vec<String> = Vec::new();
    for a in &ist.anahtarlar {
        let uyan: Vec<&Value> = p.bankalar.iter().filter(|b| crate::icra_haciz_varlik::banka_anahtari(&teb::metin(b, "ilgili")) == *a).collect();
        match uyan.as_slice() {
            [b] => {
                if !secili.iter().any(|x| std::ptr::eq(*x, *b)) {
                    secili.push(b);
                }
            }
            [] => eksik += 1,
            _ => coklu.push(a.clone()),
        }
    }
    let istenen = ist.bankalar.len() + ist.anahtarlar.len();
    if eksik > 0 {
        return bos(Engel(format!("seçilen {istenen} bankadan {eksik}'i UYAP'ın banka haczi listesinde yok")));
    }
    if !coklu.is_empty() {
        return bos(Engel(format!("UYAP'ın banka listesinde birden çok kayda uyan banka: {}", coklu.join(", "))));
    }
    let adlar: Vec<String> = secili.iter().map(|b| teb::metin(b, "ilgili")).collect();
    let tutar = ((secili.len() as f64) * masraf(&tur) * 100.0).round() / 100.0;
    // 4) Kesinleşmiş diğer borçlular (ayar açıksa).
    let mut diger: Vec<i64> = Vec::new();
    if diger_ayari {
        if let Some(Value::Array(a)) = dosya_istegi_at(t, u, KESINLESEN_BORCLULAR, dosya, uyap_id, json!({})).await? {
            diger = a.iter().filter_map(|x| kimlik(&x["guncelKisiKurumId"])).filter(|k| *k != kkid).collect();
        }
    }
    let satir = match talep_satiri(&tur, &p, &secili, evrak, kurum, &diger) {
        Ok(s) => s,
        Err(e) => return Ok((Red(e), adlar, Some(tutar), String::new())),
    };
    let bilgiler = Value::Array(vec![satir]).to_string();
    // 5) Talep evrakı (UDF). Kimlik bayatsa yenilenip bir kez tekrarlanır.
    t.mesaj_yaz(format!("{}: banka haczi talep evrakı hazırlanıyor…", borclu.ad));
    let govde = |id: &str| json!({"dosyaId": id, "filename": dosya_no, "kisiKurumId": kkid, "talepBilgileri": bilgiler});
    let (mut st, mut udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
    if !udf_mu(st, &udf) && kimlik_bayat_mi(&String::from_utf8_lossy(&udf)) {
        if let Some(yeni) = kimlik_yenile(t, u, dosya, uyap_id).await? {
            *uyap_id = yeni;
            (st, udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
        }
    }
    if !udf_mu(st, &udf) {
        return Ok((Red(format!("UYAP talep evrakını hazırlamadı (HTTP {st}): {}", kisalt(&udf))), adlar, Some(tutar), String::new()));
    }
    let metin = crate::udf_oku::oku(&udf).map(|x| x.metin).unwrap_or_else(|| String::from_utf8_lossy(&udf).into_owned());
    let ozet: String = metin.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(900).collect();
    if !metin_uygun(&metin, evrak) {
        return Ok((Red("UYAP'ın hazırladığı evrakta banka haczi metni görünmüyor; gönderilmedi".into()), adlar, Some(tutar), ozet));
    }
    if ist.onizleme {
        return Ok((Engel("önizleme: talep hazırlandı, gönderilmedi".into()), adlar, Some(tutar), ozet));
    }
    // 6) E-imza (hata kart / PIN sorunudur: iş durur).
    let ad = format!("{}_Banka_Haczi_Talebi", dosya_no.replace(['/', '\\'], "_"));
    t.mesaj_yaz(format!("{}: talep e-imzayla imzalanıyor…", borclu.ad));
    let imzali = u.imzala(udf, format!("{ad}.udf")).await.map_err(|e| format!("{e}. Banka haczi talebi gönderilmedi."))?;
    // 7) Gönderim (yazma; yeniden denenmez).
    t.mesaj_yaz(format!("{}: banka haczi talebi gönderiliyor ({} banka, {} TL, e-barobirlik kart)…", borclu.ad, secili.len(), tutar_metni(tutar)));
    let imzali_ad = format!("{ad}_imzali.udf");
    let s = match u.yukle(TALEP_GONDER, gonderim_alanlari(uyap_id, kkid, tutar, &bilgiler, &imzali_ad, imzali)).await {
        Ok(Some(v)) if teb::metin(&v, "type") == "success" => Gonderildi(html_temizle(&teb::metin(&v, "message"))),
        Ok(v) => {
            let m = v.as_ref().map(|v| html_temizle(&teb::metin(v, "message"))).filter(|m| !m.is_empty()).unwrap_or_else(|| neden(&v));
            Red(format!("UYAP gönderimi kabul etmedi: {m}"))
        }
        Err(e) if e.starts_with(AG_ONEKI) => Belirsiz(e.trim_start_matches(AG_ONEKI).to_string()),
        Err(e) => return Err(e),
    };
    Ok((s, adlar, Some(tutar), ozet))
}

/// Tek dosya işinin banka haczi adımı. Gönderim sonucu `haciz_talebi_gonderim`e yazılır (önizleme yazılmaz), rapora ve
/// bitiş mesajına geçer.
pub(crate) async fn adim<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str, ist: &BankaIstegi) -> Result<(), String> {
    let i2 = ist.clone();
    let (borclu, dosya_no, evrak, diger) = vt(move |c| bilgiler_oku(c, dosya, &i2)).await?;
    t.asama("banka", 1);
    let sonuc = gonder(t, u, dosya, uyap_id, &dosya_no, &borclu, ist, &evrak, diger).await;
    let (s, adlar, tutar, ozet) = match &sonuc {
        Ok(x) => x.clone(),
        Err(e) => (Sonuc::Engel(e.clone()), Vec::new(), None, String::new()),
    };
    let (kod, mesaj) = match &s {
        Sonuc::Gonderildi(m) => ("gonderildi", m.clone()),
        Sonuc::Red(m) => ("red", m.clone()),
        Sonuc::Engel(m) => ("engel", m.clone()),
        Sonuc::Belirsiz(m) => ("belirsiz", m.clone()),
    };
    if !ist.onizleme {
        let yazan = crate::kimlik::ofis_hesabi().unwrap_or_default();
        let konu: String = adlar.join(", ").chars().take(400).collect();
        let anahtar: String = adlar.iter().map(|a| banka_anahtari(a)).collect::<Vec<_>>().join(",").chars().take(400).collect();
        let (bag, m2) = (borclu.bag, mesaj.clone());
        vt(move |c| {
            c.execute(
                "INSERT INTO haciz_talebi_gonderim (dosya_id, dosyataraf_id, kalem, konu, konu_anahtari, sonuc, mesaj, tutar, yazan)
                 VALUES ($1, $2, 'banka', $3, $4, $5, $6, ($7::float8)::numeric(12,2), $8)",
                &[&dosya, &bag, &konu, &anahtar, &kod, &m2, &tutar, &yazan],
            )
            .map(|_| ())
            .map_err(hata)
        })
        .await?;
    }
    let bankalar = if adlar.is_empty() { String::new() } else { format!(" ({})", adlar.join(", ")) };
    let tl = tutar.map(|x| format!(", {} TL", tutar_metni(x))).unwrap_or_default();
    let ozet_satiri = match &s {
        _ if ist.onizleme && matches!(s, Sonuc::Engel(_)) && !ozet.is_empty() => {
            format!("✔ {etiket}: banka haczi talebi hazırlandı, GÖNDERİLMEDİ (önizleme){bankalar}{tl}. Evrak metni: {ozet}")
        }
        Sonuc::Gonderildi(m) => format!("✔ {etiket}: {} bankaya haciz talebi gönderildi{bankalar}{tl}, e-barobirlik kart.{}",
            adlar.len(), if m.is_empty() { String::new() } else { format!(" UYAP: {m}") }),
        Sonuc::Red(m) => format!("✘ {etiket}: banka haczi talebi gönderilemedi — {m}."),
        Sonuc::Engel(m) => format!("✘ {etiket}: banka haczi talebi gönderilmedi — {m}."),
        Sonuc::Belirsiz(m) => format!("? {etiket}: gönderim sırasında bağlantı koptu ({m}); talebin UYAP'a ulaşıp ulaşmadığı bilinmiyor — evrak listesinden kontrol edin."),
    };
    {
        let mut g = t.inner.lock().unwrap();
        g.rapor.push(ozet_satiri.clone());
        g.maas_sonuc = ozet_satiri.trim_start_matches(['✔', '✘', '?', ' ']).chars().take(400).collect();
    }
    match sonuc {
        Err(e) => Err(e),
        Ok(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn params() -> Value {
        json!([
            [{"ilgili": "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ", "ilgiliKisiIlkKisiKurumId": 183262875},
             {"ilgili": "ZİRAAT KATILIM BANKASI ANONİM ŞİRKETİ", "ilgiliKisiIlkKisiKurumId": 165057828},
             {"ilgili": "AKBANK T.A.Ş.", "ilgiliKisiIlkKisiKurumId": "777"}],
            [{"kod": "HTBLG0001", "aciklama": "Vadesiz", "tktId": 11}, {"kod": "HTBLG0002", "aciklama": "Vadeli", "tktId": 12}],
            [{"name": "89/1 Haciz İhbarnamesi", "value": "IHB"}, {"name": "Haciz Müzekkeresi", "value": "MZK"}, {"name": "89/2", "value": "IHB_2"}],
            [{"name": "Maaş Hesabı Hariç", "value": "MAAS"}, {"name": "Belediye Hariç", "value": "BELEDIYE"}]
        ])
    }

    #[test]
    fn talep_satiri_portal_bicimi() {
        let tur = json!({"grupKodu": 0, "talepKodu": 4, "talepAdi": "Banka Haczi Talebi", "talepMasrafi": 28.7, "className": "AvukatTalepBankaHacziDVO", "postaMasrafId": 3585});
        let p = parametreler(&Some(params())).unwrap();
        let secili: Vec<&Value> = p.bankalar.iter().take(2).collect();
        let r = talep_satiri(&tur, &p, &secili, "IHB", false, &[]).unwrap();
        assert_eq!(r["bankaList"], "183262875,165057828");
        assert_eq!(r["bankaListStr"], "TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI ANONİM ŞİRKETİ, ZİRAAT KATILIM BANKASI ANONİM ŞİRKETİ");
        assert_eq!((r["hesapList"].clone(), r["hesapListStr"].clone()), (json!("11,12"), json!("Vadesiz, Vadeli")));
        assert_eq!((r["evrakAdi"].clone(), r["evrakAdiSTR"].clone(), r["haricAdi"].clone(), r["haricAdiSTR"].clone()),
                   (json!("IHB"), json!("89/1 Haciz İhbarnamesi"), json!("MAAS"), json!("Maaş Hesabı Hariç")));
        assert_eq!((r["masraf"].clone(), r["dogmusDogacakAlacaklar"].clone(), r["tarafList"].clone()), (json!(57.4), json!(true), json!("")));
        assert_eq!((r["className"].clone(), r["postaMasrafId"].clone(), r["id"].clone()), (json!("AvukatTalepBankaHacziDVO"), json!(3585), json!(0)), "tür alanları korunur");
        assert_eq!(r["fields"].as_array().unwrap().len(), 5);
        // 3 × 28,7 kayan nokta: iki haneye yuvarlanır.
        let uc: Vec<&Value> = p.bankalar.iter().collect();
        assert_eq!(talep_satiri(&tur, &p, &uc, "IHB", false, &[]).unwrap()["masraf"].as_f64(), Some(86.1));
        // Kurum borçlu: BELEDIYE; müzekkere; diğer borçlular.
        let k = talep_satiri(&tur, &p, &secili, "MZK", true, &[5, 6]).unwrap();
        assert_eq!((k["haricAdi"].clone(), k["evrakAdiSTR"].clone(), k["tarafList"].clone()), (json!("BELEDIYE"), json!("Haciz Müzekkeresi"), json!("5,6")));
        assert!(talep_satiri(&tur, &p, &secili, "XYZ", false, &[]).is_err());
    }

    #[test]
    fn istek_ve_metin() {
        let i = istek_coz(&json!({"bag": 3, "bankalar": [5, 2, 5], "onizleme": true})).unwrap().unwrap();
        assert_eq!(i, BankaIstegi { bag: 3, bankalar: vec![2, 5], anahtarlar: vec![], onizleme: true });
        assert!(istek_coz(&json!({"bag": 3, "bankalar": []})).is_err());
        let i = istek_coz(&json!({"bag": 3, "anahtarlar": ["ziraat", " ", "akbank", "ziraat"]})).unwrap().unwrap();
        assert_eq!((i.bankalar.len(), i.anahtarlar), (0, vec!["akbank".to_string(), "ziraat".to_string()]));
        assert_eq!(istek_coz(&Value::Null).unwrap(), None);
        assert!(metin_uygun("1-ZİRAAT BANKASI nın vadesiz hesap türlerine ... 89/1 haciz ihbarnamesi gönderilmesini talep ederim.", "IHB"));
        assert!(!metin_uygun("Maaşının 1/4 üne haciz", "IHB"));
        assert!(kurum_mu(&json!({"kurumDVO": {"kurumAdi": "X"}})) && !kurum_mu(&json!({"kisiTumDVO": {"adi": "A"}})));
    }

    /// Bütün akış sahte UYAP ile: önizleme (gönderim yok) ve gönderim; listede olmayan banka engeli.
    #[test]
    fn gonderim_akisi() {
        use crate::icra_guncelle::{Kapsam, Mod, SahteUyap};
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let borclu = BizimBorclu { bag: 1, ad: "AHMET YILMAZ".into(), kimlikler: vec!["11111111110".into()] };
        let calis = |ist: BankaIstegi, diger: bool| {
            let u = SahteUyap::yeni(Box::new(move |uc: &str, _g: &Value| {
                Ok(Some(match uc {
                    BORCLU_LISTESI => json!([{"kisiKurumId": 501, "kisiTumDVO": {"tcKimlikNo": "11111111110", "adi": "AHMET", "soyadi": "YILMAZ"}}]),
                    TALEP_LISTESI => json!([{"grupKodu": 0, "talepKodu": 1, "talepMasrafi": 440}, {"grupKodu": 0, "talepKodu": 4, "talepAdi": "Banka Haczi Talebi", "talepMasrafi": 28.7}]),
                    BANKA_PARAMS => params(),
                    KESINLESEN_BORCLULAR => json!([{"guncelKisiKurumId": 501}, {"guncelKisiKurumId": 602}]),
                    TALEP_HAZIRLA => json!("<template><content><![CDATA[1-TÜRKİYE CUMHURİYETİ ZİRAAT BANKASI nın Vadesiz hesap türlerine 89/1 haciz ihbarnamesi gönderilmesini talep ederim.]]></content></template>"),
                    TALEP_GONDER => json!({"type": "success", "message": "Talebiniz gönderildi."}),
                    _ => Value::Null,
                }))
            }));
            let t = Tarama::new(Mod::Dosya, Kapsam::default());
            let mut uid = "U1".to_string();
            let r = rt.block_on(gonder(&t, &u, 1, &mut uid, "2025/900101", &borclu, &ist, "IHB", diger)).unwrap();
            let cagri = u.cagrilar.lock().unwrap().clone();
            (r, cagri)
        };
        let adlar = |c: &[(String, Value)]| c.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
        // 1) Önizleme: hazırlanır, imza ve gönderim YOK.
        let (r, c) = calis(BankaIstegi { bag: 1, bankalar: vec![183262875, 165057828], onizleme: true, ..Default::default() }, false);
        assert!(matches!(&r.0, Sonuc::Engel(m) if m.starts_with("önizleme")) && r.2 == Some(57.4) && r.3.contains("89/1"), "{r:?}");
        assert_eq!(adlar(&c), vec![BORCLU_LISTESI, TALEP_LISTESI, BANKA_PARAMS, TALEP_HAZIRLA]);
        // 2) Gönderim: tutar 2 × 28,70; ödeme e-barobirlik; diğer borçlular ayarı açık → asıl borçlu dışındaki kimlik.
        let (r, c) = calis(BankaIstegi { bag: 1, bankalar: vec![183262875, 165057828], onizleme: false, ..Default::default() }, true);
        assert!(matches!(r.0, Sonuc::Gonderildi(_)) && r.1.len() == 2, "{r:?}");
        assert_eq!(adlar(&c), vec![BORCLU_LISTESI, TALEP_LISTESI, BANKA_PARAMS, KESINLESEN_BORCLULAR, TALEP_HAZIRLA, "IMZA", TALEP_GONDER]);
        let g = &c.iter().find(|x| x.0 == TALEP_GONDER).unwrap().1;
        assert_eq!((g["tutar"].as_str(), g["odemeTipi"].as_str(), g["kisiKurumId"].as_str(), g["talepGrupId"].as_str()), (Some("57.4"), Some("7"), Some("501"), Some("0")));
        let tb: Value = serde_json::from_str(g["talepBilgileri"].as_str().unwrap()).unwrap();
        assert_eq!((tb[0]["talepKodu"].clone(), tb[0]["tarafList"].clone(), tb[0]["bankaList"].clone()), (json!(4), json!("602"), json!("183262875,165057828")));
        // 3) UYAP listesinde olmayan banka: engel, hazırlama yok.
        let (r, c) = calis(BankaIstegi { bag: 1, bankalar: vec![183262875, 999], onizleme: false, ..Default::default() }, false);
        assert!(matches!(&r.0, Sonuc::Engel(m) if m.contains("listesinde yok")), "{r:?}");
        assert!(!adlar(&c).iter().any(|x| x == TALEP_HAZIRLA || x == TALEP_GONDER));
        // 4) Anahtarla seçim (sorgudaki "T.C. ZİRAAT BANKASI A.Ş." ↔ UYAP'taki uzun ad): Ziraat ve Akbank seçilir,
        //    Ziraat Katılım seçilmez.
        let anahtar = |a: &[&str]| BankaIstegi { bag: 1, anahtarlar: a.iter().map(|s| s.to_string()).collect(), onizleme: true, ..Default::default() };
        let (r, _) = calis(anahtar(&["ziraat", "akbank"]), false);
        assert!(matches!(&r.0, Sonuc::Engel(m) if m.starts_with("önizleme")) && r.1.len() == 2 && r.2 == Some(57.4), "{r:?}");
        assert!(r.1.iter().any(|a| a.starts_with("TÜRKİYE")) && !r.1.iter().any(|a| a.contains("KATILIM")), "{r:?}");
        let (r, c) = calis(anahtar(&["ziraat", "olmayan"]), false);
        assert!(matches!(&r.0, Sonuc::Engel(m) if m.contains("2 bankadan 1'i")), "{r:?}");
        assert!(!adlar(&c).iter().any(|x| x == TALEP_HAZIRLA));
    }
}
