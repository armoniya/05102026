//! Alacaklı olduğu dosyaya haciz talebi (05.12.2026; kullanıcı isteği: Çeşme İcra 2026/984'te İcra Dosyası sorgusu
//! borçlunun Aydın'da alacaklı olduğu iki dosya buldu; "bu dosyalara haciz gönderme talebini öğrenip koda ekle").
//! Dosya penceresi → Sorgu sonuçları → İcra dosyası → "Haciz gönder". Tek dosya işinin adımı
//! (`"alacak_haczi": {bag, dosyalar: [{birim, dosya_no}], onizleme}`). Seçilen dosyalar TEK talepte, tek e-imzayla.
//!
//! UYAP (portalın main.js'i, 05.12.2026: Sorgular ekranında `"icra_dosyasi"` kartı talepKodu 7'yi bağlar; İcra Dosyası
//! bileşeninin "Haciz Talebine Ekle" düğmesi, MTS dosyasında (tür 294) gösterilmez). Talep satırı:
//!   {...talep türü, sorguId: 0, dosyaId: BULUNAN dosyanın UYAP kimliği, kisiKurumId: borçlunun O dosyadaki
//!    `guncelKisiKurumId`'si, birimAdi, dosyaNo, dosyaTurKod: BİZİM dosyanın tür kodu, masraf: talepMasrafi,
//!    fields: [Birim Adı, Dosya No]}
//! Akış (banka / maaş haczi ile aynı): `dosya_borclu_list` → `getPortalAvukatTalepList {islemTuru:"haciz"}` (talepKodu 7)
//! → `getIcraTalepEvrakHazirla.uyap` (UDF) → metin denetimi → (önizlemede burada durur) → e-imza →
//! `avukatIcraTalepEvrakiGonder.ajx` (haciz grubu, tutar = dosya sayısı × masraf, e-barobirlik kart).
//!
//! Bulunan dosyanın UYAP kimliği OTURUMA bağlıdır. Sorgu bu program açıkken ve [`TAZE_DK`] dakika içinde yapıldıysa
//! kayıtlı kimlik kullanılır; değilse İcra Dosyası sorgusu yeniden yapılır (1 sorgu hakkı; hak yoksa gönderilmez:
//! ücretli sorguya girilmez).
//! Her gönderim denemesi `haciz_talebi_gonderim`e yazılır (kalem 'alacak', konu_anahtari: "birim|dosya no" virgülle).
//! Önizleme yazılmaz. Gönderim (yazma) yeniden denenmez.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde_json::{json, Value};

use crate::borclu_sorgu::{icra_dosyasi_satirlari, kalan_hak, BAKIYE, ICRA_DOSYASI};
use crate::icra_guncelle::{dosya_istegi_at, kimlik_bayat_mi, kimlik_yenile, vt, Tarama, Uyap, AG_ONEKI, BORCLU_LISTESI};
use crate::icra_kesinlestirme::{eslesir, html_temizle, kisalt, kisi_kurum_id, neden, udf_mu, BizimBorclu, TALEP_GONDER, TALEP_HAZIRLA, TALEP_LISTESI};
use crate::icra_tebligat as teb;
use crate::maas_haczi_gonder::{gonderim_alanlari, masraf, tutar_metni, Sonuc};

pub const ALACAK_TALEP_KODU: i64 = 7;
/// MTS dosyası: portal bu talebi göstermez.
const MTS_TUR_KODU: i32 = 294;
/// Kayıtlı sorgunun UYAP kimlikleri bu kadar dakika (ve yalnız aynı program açıkken) kullanılır.
pub const TAZE_DK: u64 = 60;
const EN_COK_DOSYA: usize = 20;
const SAYFA: usize = 100;
const EN_COK_SAYFA: i64 = 20;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Bu program açıkken yapılan İcra Dosyası sorguları: (dosya, borçlu bağı) → zaman (`borclu_sorgu` yazar).
fn taze_depo() -> &'static Mutex<HashMap<(i64, i64), Instant>> {
    static D: OnceLock<Mutex<HashMap<(i64, i64), Instant>>> = OnceLock::new();
    D.get_or_init(|| Mutex::new(HashMap::new()))
}

pub(crate) fn sorgu_yapildi(dosya: i64, bag: i64) {
    taze_depo().lock().unwrap().insert((dosya, bag), Instant::now());
}

fn taze_mi(dosya: i64, bag: i64) -> bool {
    taze_depo().lock().unwrap().get(&(dosya, bag)).is_some_and(|z| z.elapsed().as_secs() < TAZE_DK * 60)
}

/// Daire + dosya numarası karşılaştırma anahtarı (boşluk / harf farkı gözetilmez).
pub fn dosya_anahtari(birim: &str, no: &str) -> String {
    let n = |s: &str| teb::tr_kucuk(s).split_whitespace().collect::<Vec<_>>().join(" ");
    format!("{}|{}", n(birim), n(no))
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct AlacakIstegi {
    pub bag: i64,
    /// (birim adı, dosya no)
    pub dosyalar: Vec<(String, String)>,
    pub onizleme: bool,
}

pub fn istek_coz(v: &Value) -> Result<Option<AlacakIstegi>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let bag = v["bag"].as_i64().filter(|b| *b > 0).ok_or("Alacak haczi: borçlu seçilmedi.")?;
    let mut dosyalar: Vec<(String, String)> = Vec::new();
    for d in v["dosyalar"].as_array().ok_or("Alacak haczi: dosya seçilmedi.")? {
        let (b, n) = (teb::metin(d, "birim").trim().to_string(), teb::metin(d, "dosya_no").trim().to_string());
        if b.is_empty() || n.is_empty() || b.chars().count() > 300 || n.chars().count() > 60 {
            return Err("Alacak haczi: dosyanın birimi ya da numarası geçersiz.".into());
        }
        if !dosyalar.iter().any(|(x, y)| dosya_anahtari(x, y) == dosya_anahtari(&b, &n)) {
            dosyalar.push((b, n));
        }
    }
    if dosyalar.is_empty() || dosyalar.len() > EN_COK_DOSYA {
        return Err(format!("Alacak haczi: 1 ile {EN_COK_DOSYA} arasında dosya seçin."));
    }
    Ok(Some(AlacakIstegi { bag, dosyalar, onizleme: v["onizleme"].as_bool().unwrap_or(false) }))
}

/// Talebin hedefi: sorgu sonucundaki bulunan dosya.
#[derive(Debug, Clone, PartialEq)]
pub struct Hedef {
    pub birim: String,
    pub no: String,
    pub uyap_id: String,
    pub kisi: Option<i64>,
}

fn hedef_coz(r: &Value) -> Hedef {
    let m = |a: &str| teb::metin(r, a).split_whitespace().collect::<Vec<_>>().join(" ");
    Hedef { birim: m("birimAdi"), no: m("dosyaNo"), uyap_id: m("dosyaId"), kisi: r["guncelKisiKurumId"].as_i64().or_else(|| teb::metin(r, "guncelKisiKurumId").trim().parse().ok()) }
}

/// Portalın talep satırı ("Haciz Talebine Ekle").
pub fn talep_satiri(tur: &Value, h: &Hedef, tur_kod: i32) -> Value {
    let mut r = tur.clone();
    r["sorguId"] = json!(0);
    r["dosyaId"] = json!(h.uyap_id);
    r["kisiKurumId"] = json!(h.kisi);
    r["birimAdi"] = json!(h.birim);
    r["dosyaNo"] = json!(h.no);
    r["dosyaTurKod"] = json!(tur_kod);
    r["masraf"] = json!(masraf(tur));
    r["fields"] = json!([{"id": "birimAdi", "title": "Birim Adı"}, {"id": "dosyaNo", "title": "Dosya No"}]);
    r["id"] = json!(0);
    r
}

/// Hazırlanan evrak alacak haczi talebi mi: "haciz" geçer ve her hedef dosyanın numarası metinde var.
pub fn metin_uygun(metin: &str, hedefler: &[Hedef]) -> bool {
    let m = teb::tr_kucuk(metin);
    let duz: String = m.chars().filter(|c| !c.is_whitespace()).collect();
    (m.contains("haciz") || m.contains("haczi")) && hedefler.iter().all(|h| duz.contains(&teb::tr_kucuk(&h.no).chars().filter(|c| !c.is_whitespace()).collect::<String>()))
}

// ── Veritabanı ───────────────────────────────────────────────────────────────────────────────────

struct Bilgi {
    borclu: BizimBorclu,
    dosya_no: String,
    tur_kod: i32,
    /// Son İcra Dosyası sorgusundaki seçilen dosyalar (bulunamayan: yok).
    hedefler: Vec<Hedef>,
    eksik: Vec<String>,
    il: Option<i64>,
}

fn bilgiler_oku<C: postgres::GenericClient>(c: &mut C, dosya: i64, ist: &AlacakIstegi) -> Result<Bilgi, String> {
    let borclu = crate::icra_kesinlestirme::dosya_borclulari(c, dosya)?.into_iter().find(|b| b.bag == ist.bag).ok_or("Borçlu bu dosyada bulunamadı.")?;
    let s = c.query_one("SELECT dosya_no, tur_kod FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?;
    let (dosya_no, tur_kod): (String, i32) = (s.get(0), s.get(1));
    let son: Option<i64> = c
        .query_opt(
            "SELECT id FROM borclu_sorgu WHERE dosya_id = $1 AND borclu_id = $2 AND sorgu_turu = 'icra_dosyasi' AND durum = 'var'
              ORDER BY sorgulama_zamani DESC NULLS LAST, id DESC LIMIT 1",
            &[&dosya, &ist.bag],
        )
        .map_err(hata)?
        .map(|r| r.get(0));
    let Some(son) = son else { return Err("Bu borçlunun sonuçlu İcra Dosyası sorgusu yok.".into()) };
    let satirlar = c
        .query(
            "SELECT birim_adi, dosya_no, uyap_dosya_id, guncel_kisi_kurum_id, il FROM sorgu_icra_dosyasi WHERE sorgu_id = $1 ORDER BY sira",
            &[&son],
        )
        .map_err(hata)?;
    let mut hedefler = Vec::new();
    let mut eksik = Vec::new();
    let mut il = None;
    for (b, n) in &ist.dosyalar {
        let a = dosya_anahtari(b, n);
        match satirlar.iter().find(|r| dosya_anahtari(&r.get::<_, String>(0), &r.get::<_, String>(1)) == a) {
            Some(r) => {
                il = il.or(r.get::<_, Option<i32>>(4).map(i64::from));
                hedefler.push(Hedef { birim: r.get(0), no: r.get(1), uyap_id: r.get(2), kisi: r.get(3) });
            }
            None => eksik.push(format!("{b} {n}")),
        }
    }
    Ok(Bilgi { borclu, dosya_no, tur_kod, hedefler, eksik, il })
}

/// Bu dosyada programdan gönderilmiş alacak haczi talepleri: (borçlu bağı, dosya anahtarları, gün, sonuç).
pub fn son_gonderimler<C: postgres::GenericClient>(c: &mut C, dosya: i64) -> Result<Vec<Value>, String> {
    Ok(c
        .query(
            "SELECT coalesce(dosyataraf_id, 0), konu_anahtari, to_char(zaman AT TIME ZONE 'Europe/Istanbul', 'YYYY-MM-DD'), sonuc
               FROM haciz_talebi_gonderim WHERE dosya_id = $1 AND kalem = 'alacak' ORDER BY zaman DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|r| {
            json!({"bag": r.get::<_, i64>(0), "anahtarlar": r.get::<_, String>(1).split(',').filter(|s| !s.is_empty()).collect::<Vec<_>>(),
                   "gun": r.get::<_, Option<String>>(2), "sonuc": r.get::<_, String>(3)})
        })
        .collect())
}

/// Yenilenen İcra Dosyası sorgusu: taze hedefler, rapor notu ve veritabanına yazılacak sonuç (ham, (hak önce, sonra)).
struct Yenilenen {
    hedefler: Vec<Hedef>,
    not: String,
    kayit: Option<(Option<Value>, (Option<i64>, Option<i64>))>,
}

/// Gönderim adımının çıktısı.
#[derive(Debug, Clone)]
pub struct Cikti {
    pub sonuc: Sonuc,
    pub hedefler: Vec<Hedef>,
    pub tutar: Option<f64>,
    pub ozet: String,
    pub not: String,
    pub sorgu_kaydi: Option<(Option<Value>, (Option<i64>, Option<i64>))>,
}

// ── UYAP adımları ────────────────────────────────────────────────────────────────────────────────

/// Sorgu yeniden yapılır ve seçilen dosyaların taze kimlikleri alınır. Hak yoksa `Err(neden)` (gönderilmez).
async fn yeniden_sorgula<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    kisi: i64,
    il: Option<i64>,
    secim: &[Hedef],
    ad: &str,
) -> Result<Result<Yenilenen, String>, String> {
    let once = kalan_hak(&dosya_istegi_at(t, u, BAKIYE, dosya, uyap_id, json!({})).await?);
    if once.unwrap_or(0) < 1 {
        return Ok(Err("bulunan dosyaların UYAP kimliği eskidi ve İcra Dosyası sorgusunu yenilemek için ücretsiz sorgu hakkı yok (ücretli sorguya girilmedi)".into()));
    }
    let mut bulunan: Vec<Hedef> = Vec::new();
    let mut ham_satirlar: Vec<Value> = Vec::new();
    let mut ilk: Option<Value> = None;
    let mut hak = once;
    for sayfa in 1..=EN_COK_SAYFA {
        t.ind.iptal_kontrol()?;
        t.mesaj_yaz(format!("{ad}: İcra Dosyası sorgusu yenileniyor (sayfa {sayfa})…"));
        let mut g = json!({"kisiKurumId": kisi, "pageSize": SAYFA, "pageNumber": sayfa});
        if let Some(il) = il {
            g["il"] = json!(il);
        }
        let y = dosya_istegi_at(t, u, ICRA_DOSYASI, dosya, uyap_id, g).await?;
        let s = y.as_ref().map(icra_dosyasi_satirlari).unwrap_or_default();
        let n = s.len();
        bulunan.extend(s.iter().map(hedef_coz));
        ham_satirlar.extend(s);
        if ilk.is_none() {
            ilk = y;
        }
        let sonra = kalan_hak(&dosya_istegi_at(t, u, BAKIYE, dosya, uyap_id, json!({})).await?);
        let tamam = secim.iter().all(|h| bulunan.iter().any(|b| dosya_anahtari(&b.birim, &b.no) == dosya_anahtari(&h.birim, &h.no)));
        if tamam || n < SAYFA {
            hak = sonra;
            break;
        }
        // Sonraki sayfa hak düşürdüyse durulur (borclu_sorgu ile aynı kural).
        if sayfa > 1 && sonra < hak {
            hak = sonra;
            break;
        }
        hak = sonra;
    }
    let hak_metni = match (once, hak) {
        (Some(o), Some(s)) => format!("İcra Dosyası sorgusu yenilendi (kalan hak {o}→{s})"),
        _ => "İcra Dosyası sorgusu yenilendi".into(),
    };
    let mut ham = ilk;
    if let Some(h) = ham.as_mut().filter(|h| h.is_object()) {
        if !ham_satirlar.is_empty() {
            h["sorguSonucDVO"] = Value::Array(ham_satirlar.clone());
        }
        if let Some(il) = il {
            h["_il"] = json!(il);
        }
    }
    let kayit = (!ham_satirlar.is_empty()).then(|| (ham, (once, hak)));
    let mut out = Vec::new();
    for h in secim {
        match bulunan.iter().find(|b| dosya_anahtari(&b.birim, &b.no) == dosya_anahtari(&h.birim, &h.no)) {
            Some(b) => out.push(b.clone()),
            None => return Ok(Err(format!("{hak_metni}; {} {} artık sonuçta yok", h.birim, h.no))),
        }
    }
    Ok(Ok(Yenilenen { hedefler: out, not: hak_metni, kayit }))
}

/// Dış hata: ağ (okumada), iptal, e-imza.
#[allow(clippy::too_many_arguments)]
async fn gonder<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    dosya_no: &str,
    tur_kod: i32,
    borclu: &BizimBorclu,
    hedefler: Vec<Hedef>,
    taze: bool,
    il: Option<i64>,
    onizleme: bool,
) -> Result<Cikti, String> {
    use Sonuc::*;
    let mut not = String::new();
    let mut sorgu_kaydi = None;
    macro_rules! don {
        ($s:expr, $h:expr, $t:expr, $o:expr) => {
            return Ok(Cikti { sonuc: $s, hedefler: $h, tutar: $t, ozet: $o, not, sorgu_kaydi })
        };
    }
    if tur_kod == MTS_TUR_KODU {
        don!(Engel("MTS dosyasında bu talep gönderilemez (UYAP göstermiyor)".into()), hedefler, None, String::new());
    }
    // 1) Borçlunun UYAP kimliği.
    t.mesaj_yaz(format!("{}: borçlu listesi alınıyor…", borclu.ad));
    let liste = match dosya_istegi_at(t, u, BORCLU_LISTESI, dosya, uyap_id, json!({})).await? {
        Some(Value::Array(a)) => a,
        v => don!(Red(format!("UYAP borçlu listesi alınamadı ({})", neden(&v))), hedefler, None, String::new()),
    };
    let adaylar: Vec<&Value> = liste.iter().filter(|r| r.is_object() && eslesir(borclu, r)).collect();
    let kkid = match adaylar.as_slice() {
        [r] => match kisi_kurum_id(r) {
            Some(k) => k,
            None => don!(Engel("UYAP borçlu kaydında kişi / kurum kimliği yok".into()), hedefler, None, String::new()),
        },
        [] => don!(Engel("borçlu UYAP'ın borçlu listesinde eşleşmedi".into()), hedefler, None, String::new()),
        _ => don!(Engel("UYAP'ın borçlu listesinde bu borçluya birden çok kayıt uyuyor".into()), hedefler, None, String::new()),
    };
    // 2) Talep türü.
    let v = dosya_istegi_at(t, u, TALEP_LISTESI, dosya, uyap_id, json!({"islemTuru": "haciz"})).await?;
    let tur = match &v {
        Some(Value::Array(a)) => a.iter().find(|x| x["talepKodu"].as_i64() == Some(ALACAK_TALEP_KODU)).cloned(),
        _ => don!(Red(format!("UYAP haciz talep türleri alınamadı ({})", neden(&v))), hedefler, None, String::new()),
    };
    let Some(tur) = tur else {
        don!(Engel("UYAP'ın haciz talep listesinde alacaklı olduğu dosyaya haciz talebi yok (dosya durumu izin vermiyor)".into()), hedefler, None, String::new());
    };
    // 3) Bulunan dosyaların UYAP kimlikleri: kayıtlı (taze) ya da sorgu yenilenerek.
    let hedefler = if taze && hedefler.iter().all(|h| !h.uyap_id.is_empty()) {
        hedefler
    } else {
        match yeniden_sorgula(t, u, dosya, uyap_id, kkid, il, &hedefler, &borclu.ad).await? {
            Ok(y) => {
                not = y.not;
                sorgu_kaydi = y.kayit;
                y.hedefler
            }
            Err(e) => don!(Engel(e), hedefler, None, String::new()),
        }
    };
    if let Some(h) = hedefler.iter().find(|h| h.uyap_id.is_empty() || h.kisi.is_none()) {
        don!(Engel(format!("{} {}: UYAP kimliği ya da borçlunun o dosyadaki kimliği yok", h.birim, h.no)), hedefler, None, String::new());
    }
    let tutar = ((hedefler.len() as f64) * masraf(&tur) * 100.0).round() / 100.0;
    let satirlar: Vec<Value> = hedefler.iter().map(|h| talep_satiri(&tur, h, tur_kod)).collect();
    let bilgiler = Value::Array(satirlar).to_string();
    // 4) Talep evrakı (UDF). Kimlik bayatsa yenilenip bir kez tekrarlanır.
    t.mesaj_yaz(format!("{}: alacak haczi talep evrakı hazırlanıyor…", borclu.ad));
    let govde = |id: &str| json!({"dosyaId": id, "filename": dosya_no, "kisiKurumId": kkid, "talepBilgileri": bilgiler});
    let (mut st, mut udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
    if !udf_mu(st, &udf) && kimlik_bayat_mi(&String::from_utf8_lossy(&udf)) {
        if let Some(yeni) = kimlik_yenile(t, u, dosya, uyap_id).await? {
            *uyap_id = yeni;
            (st, udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
        }
    }
    if !udf_mu(st, &udf) {
        don!(Red(format!("UYAP talep evrakını hazırlamadı (HTTP {st}): {}", kisalt(&udf))), hedefler, Some(tutar), String::new());
    }
    let metin = crate::udf_oku::oku(&udf).map(|x| x.metin).unwrap_or_else(|| String::from_utf8_lossy(&udf).into_owned());
    let ozet: String = metin.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(900).collect();
    if !metin_uygun(&metin, &hedefler) {
        don!(Red("UYAP'ın hazırladığı evrakta seçilen dosyalara haciz metni görünmüyor; gönderilmedi".into()), hedefler, Some(tutar), ozet);
    }
    if onizleme {
        don!(Engel("önizleme: talep hazırlandı, gönderilmedi".into()), hedefler, Some(tutar), ozet);
    }
    // 5) E-imza (hata kart / PIN sorunudur: iş durur).
    let ad = format!("{}_Alacak_Haczi_Talebi", dosya_no.replace(['/', '\\'], "_"));
    t.mesaj_yaz(format!("{}: talep e-imzayla imzalanıyor…", borclu.ad));
    let imzali = u.imzala(udf, format!("{ad}.udf")).await.map_err(|e| format!("{e}. Alacak haczi talebi gönderilmedi."))?;
    // 6) Gönderim (yazma; yeniden denenmez).
    t.mesaj_yaz(format!("{}: alacak haczi talebi gönderiliyor ({} dosya, {} TL, e-barobirlik kart)…", borclu.ad, hedefler.len(), tutar_metni(tutar)));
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
    Ok(Cikti { sonuc: s, hedefler, tutar: Some(tutar), ozet, not, sorgu_kaydi })
}

/// Tek dosya işinin alacak haczi adımı. Gönderim sonucu `haciz_talebi_gonderim`e yazılır (önizleme yazılmaz).
pub(crate) async fn adim<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str, ist: &AlacakIstegi) -> Result<(), String> {
    let i2 = ist.clone();
    let b = vt(move |c| bilgiler_oku(c, dosya, &i2)).await;
    t.asama("alacak", 1);
    let bos = |m: String| Cikti { sonuc: Sonuc::Engel(m), hedefler: Vec::new(), tutar: None, ozet: String::new(), not: String::new(), sorgu_kaydi: None };
    let sonuc = match b {
        Err(e) => Ok(bos(e)),
        Ok(b) if !b.eksik.is_empty() => Ok(bos(format!("son İcra Dosyası sorgusunda bulunamayan dosya: {}", b.eksik.join(", ")))),
        Ok(b) => {
            let taze = taze_mi(dosya, ist.bag);
            gonder(t, u, dosya, uyap_id, &b.dosya_no, b.tur_kod, &b.borclu, b.hedefler, taze, b.il, ist.onizleme).await
        }
    };
    let Cikti { sonuc: s, hedefler, tutar, ozet, not, sorgu_kaydi } = match &sonuc {
        Ok(x) => x.clone(),
        Err(e) => bos(e.clone()),
    };
    // Yenilenen sorgu kaydedilir: sorgu sonuçları ekranı ve sonraki gönderim taze kimlikleri görür.
    if let Some((ham, kalan)) = sorgu_kaydi {
        let bag = ist.bag;
        vt(move |c| crate::borclu_sorgu::sorgu_kaydet(c, dosya, bag, "icra_dosyasi", "var", "", kalan, &ham, &crate::borclu_sorgu::Ayrinti::Yok).map(|_| ())).await?;
        sorgu_yapildi(dosya, bag);
    }
    let (kod, mesaj) = match &s {
        Sonuc::Gonderildi(m) => ("gonderildi", m.clone()),
        Sonuc::Red(m) => ("red", m.clone()),
        Sonuc::Engel(m) => ("engel", m.clone()),
        Sonuc::Belirsiz(m) => ("belirsiz", m.clone()),
    };
    if !not.is_empty() {
        t.inner.lock().unwrap().rapor.push(format!("{etiket}: {not}."));
    }
    let adlar: Vec<String> = hedefler.iter().map(|h| format!("{} {}", h.birim, h.no)).collect();
    if !ist.onizleme && !hedefler.is_empty() {
        let yazan = crate::kimlik::ofis_hesabi().unwrap_or_default();
        let konu: String = adlar.join(", ").chars().take(400).collect();
        let anahtar: String = hedefler.iter().map(|h| dosya_anahtari(&h.birim, &h.no)).collect::<Vec<_>>().join(",").chars().take(400).collect();
        let (bag, m2) = (ist.bag, mesaj.clone());
        vt(move |c| {
            c.execute(
                "INSERT INTO haciz_talebi_gonderim (dosya_id, dosyataraf_id, kalem, konu, konu_anahtari, sonuc, mesaj, tutar, yazan)
                 VALUES ($1, $2, 'alacak', $3, $4, $5, $6, ($7::float8)::numeric(12,2), $8)",
                &[&dosya, &bag, &konu, &anahtar, &kod, &m2, &tutar, &yazan],
            )
            .map(|_| ())
            .map_err(hata)
        })
        .await?;
    }
    let liste = if adlar.is_empty() { String::new() } else { format!(" ({})", adlar.join(", ")) };
    let tl = tutar.map(|x| format!(", {} TL", tutar_metni(x))).unwrap_or_default();
    let satir = match &s {
        _ if ist.onizleme && matches!(s, Sonuc::Engel(_)) && !ozet.is_empty() => {
            format!("✔ {etiket}: alacak haczi talebi hazırlandı, GÖNDERİLMEDİ (önizleme){liste}{tl}. Evrak metni: {ozet}")
        }
        Sonuc::Gonderildi(m) => format!("✔ {etiket}: {} dosyaya alacak haczi talebi gönderildi{liste}{tl}, e-barobirlik kart.{}",
            adlar.len(), if m.is_empty() { String::new() } else { format!(" UYAP: {m}") }),
        Sonuc::Red(m) => format!("✘ {etiket}: alacak haczi talebi gönderilemedi — {m}."),
        Sonuc::Engel(m) => format!("✘ {etiket}: alacak haczi talebi gönderilmedi — {m}."),
        Sonuc::Belirsiz(m) => format!("? {etiket}: gönderim sırasında bağlantı koptu ({m}); talebin UYAP'a ulaşıp ulaşmadığı bilinmiyor — evrak listesinden kontrol edin."),
    };
    {
        let mut g = t.inner.lock().unwrap();
        g.rapor.push(satir.clone());
        g.maas_sonuc = satir.trim_start_matches(['✔', '✘', '?', ' ']).chars().take(400).collect();
    }
    match sonuc {
        Err(e) => Err(e),
        Ok(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tur() -> Value {
        json!({"grupKodu": 0, "talepKodu": 7, "talepAdi": "Alacaklı Olduğu Dosyaya Haciz Talebi", "talepMasrafi": 30.5, "className": "X"})
    }
    fn hedef(no: &str) -> Hedef {
        Hedef { birim: "Aydın 1. İcra Dairesi".into(), no: no.into(), uyap_id: format!("ID-{no}"), kisi: Some(77) }
    }

    #[test]
    fn talep_satiri_portal_bicimi() {
        let r = talep_satiri(&tur(), &hedef("2025/123"), 35);
        assert_eq!((r["talepKodu"].clone(), r["sorguId"].clone(), r["dosyaId"].clone(), r["kisiKurumId"].clone()), (json!(7), json!(0), json!("ID-2025/123"), json!(77)));
        assert_eq!((r["birimAdi"].clone(), r["dosyaNo"].clone(), r["dosyaTurKod"].clone(), r["masraf"].clone()), (json!("Aydın 1. İcra Dairesi"), json!("2025/123"), json!(35), json!(30.5)));
        assert_eq!((r["className"].clone(), r["fields"].as_array().map(Vec::len)), (json!("X"), Some(2)), "tür alanları korunur");
    }

    #[test]
    fn istek_ve_metin() {
        let i = istek_coz(&json!({"bag": 4, "dosyalar": [{"birim": "Aydın 1. İcra Dairesi", "dosya_no": "2025/1"}, {"birim": "AYDIN 1. İCRA DAİRESİ", "dosya_no": " 2025/1"}], "onizleme": true})).unwrap().unwrap();
        assert_eq!((i.bag, i.dosyalar.len(), i.onizleme), (4, 1, true), "aynı dosya bir kez");
        assert!(istek_coz(&json!({"bag": 4, "dosyalar": []})).is_err());
        assert!(istek_coz(&json!({"bag": 4, "dosyalar": [{"birim": "", "dosya_no": "1"}]})).is_err());
        assert_eq!(istek_coz(&Value::Null).unwrap(), None);
        let h = vec![hedef("2025/123"), hedef("2024/9")];
        assert!(metin_uygun("1-Aydın 1. İcra Dairesi 2025/ 123 sayılı dosyadaki alacağına HACİZ ... 2-Aydın 1. İcra Dairesi 2024/9 sayılı dosya", &h));
        assert!(!metin_uygun("1-Aydın 1. İcra Dairesi 2025/123 sayılı dosyadaki alacağına haciz", &h), "her dosya metinde olmalı");
        assert!(!metin_uygun("2025/123 2024/9 tebligat", &h));
    }

    /// Sahte UYAP: taze kimlikle önizleme ve gönderim; bayat kimlikte sorgu yenilenir; hak yoksa gönderilmez.
    #[test]
    fn gonderim_akisi() {
        use crate::icra_guncelle::{Kapsam, Mod, SahteUyap};
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let borclu = BizimBorclu { bag: 1, ad: "ÖRNEK A.Ş.".into(), kimlikler: vec!["1234567890".into()] };
        let calis = |taze: bool, hak: i64, onizleme: bool| {
            let sayac = std::sync::Arc::new(std::sync::atomic::AtomicI64::new(hak));
            let s2 = sayac.clone();
            let u = SahteUyap::yeni(Box::new(move |uc: &str, _g: &Value| {
                Ok(Some(match uc {
                    BORCLU_LISTESI => json!([{"kisiKurumId": 501, "kurumDVO": {"vergiNo": "1234567890", "kurumAdi": "ÖRNEK A.Ş."}}]),
                    TALEP_LISTESI => json!([{"grupKodu": 0, "talepKodu": 4, "talepMasrafi": 28.7}, tur()]),
                    BAKIYE => json!({"sorguKalanIslemSayisi": s2.load(std::sync::atomic::Ordering::SeqCst)}),
                    ICRA_DOSYASI => {
                        s2.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        json!({"sorguSonucDVO": [{"birimAdi": "Aydın 1. İcra Dairesi", "dosyaNo": "2025/123", "dosyaId": "YENI-1", "guncelKisiKurumId": 88},
                                                 {"birimAdi": "Aydın 2. İcra Dairesi", "dosyaNo": "2024/9", "dosyaId": "YENI-2", "guncelKisiKurumId": 89}]})
                    }
                    TALEP_HAZIRLA => json!("<template><content><![CDATA[1-Aydın 1. İcra Dairesi 2025/123 sayılı dosyadaki alacağına haciz konulmasını talep ederim.]]></content></template>"),
                    TALEP_GONDER => json!({"type": "success", "message": "Talebiniz gönderildi."}),
                    _ => Value::Null,
                }))
            }));
            let t = Tarama::new(Mod::Dosya, Kapsam::default());
            let mut uid = "U1".to_string();
            let r = rt.block_on(gonder(&t, &u, 1, &mut uid, "2026/984", 35, &borclu, vec![hedef("2025/123")], taze, Some(9), onizleme)).unwrap();
            let cagri = u.cagrilar.lock().unwrap().clone();
            (r, cagri)
        };
        let adlar = |c: &[(String, Value)]| c.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
        // 1) Taze kimlik, önizleme: sorgu yok, imza ve gönderim yok.
        let (r, c) = calis(true, 5, true);
        assert!(matches!(&r.sonuc, Sonuc::Engel(m) if m.starts_with("önizleme")) && r.tutar == Some(30.5), "{r:?}");
        assert_eq!(adlar(&c), vec![BORCLU_LISTESI, TALEP_LISTESI, TALEP_HAZIRLA]);
        // 2) Taze kimlik, gönderim: talep satırında kayıtlı kimlik.
        let (r, c) = calis(true, 5, false);
        assert!(matches!(r.sonuc, Sonuc::Gonderildi(_)), "{r:?}");
        assert_eq!(adlar(&c), vec![BORCLU_LISTESI, TALEP_LISTESI, TALEP_HAZIRLA, "IMZA", TALEP_GONDER]);
        let g = &c.iter().find(|x| x.0 == TALEP_GONDER).unwrap().1;
        let tb: Value = serde_json::from_str(g["talepBilgileri"].as_str().unwrap()).unwrap();
        assert_eq!((tb[0]["dosyaId"].clone(), tb[0]["kisiKurumId"].clone(), g["kisiKurumId"].as_str()), (json!("ID-2025/123"), json!(77), Some("501")));
        // 3) Bayat kimlik: sorgu yenilenir (il ile), taze kimlik ve borçlunun o dosyadaki kimliği kullanılır.
        let (r, c) = calis(false, 5, false);
        assert!(matches!(r.sonuc, Sonuc::Gonderildi(_)) && r.not.contains("5→4") && r.sorgu_kaydi.is_some(), "{r:?}");
        let s = &c.iter().find(|x| x.0 == ICRA_DOSYASI).unwrap().1;
        assert_eq!((s["il"].as_i64(), s["kisiKurumId"].as_i64()), (Some(9), Some(501)));
        let g = &c.iter().find(|x| x.0 == TALEP_GONDER).unwrap().1;
        let tb: Value = serde_json::from_str(g["talepBilgileri"].as_str().unwrap()).unwrap();
        assert_eq!((tb[0]["dosyaId"].clone(), tb[0]["kisiKurumId"].clone()), (json!("YENI-1"), json!(88)));
        // 4) Bayat kimlik, hak yok: sorgu ve gönderim yok.
        let (r, c) = calis(false, 0, false);
        assert!(matches!(&r.sonuc, Sonuc::Engel(m) if m.contains("sorgu hakkı yok")), "{r:?}");
        assert!(!adlar(&c).iter().any(|x| x == ICRA_DOSYASI || x == TALEP_HAZIRLA || x == TALEP_GONDER));
    }
}
