//! Maaş haczi talebi gönderimi (30.11.2026; dosya penceresi → Ne yapılacak → "Maaş haczi gönder"). Tek dosya işinin adımı
//! (`"maas_haczi": {bag, isveren, taraf_ekle}`).
//!
//! UYAP (canlıda 30.11.2026 ölçüldü; portalın main.js'i ile birebir; not `haciz-talebi-takibi`):
//!   1. `dosya_borclu_list` → borçlunun kişi / kurum kimliği.
//!   2. `getPortalAvukatTalepList {islemTuru:"haciz"}` → "Maaş Haczi Talebi" (talepKodu 1, grupKodu 0, masraf 440 TL).
//!   3. `getDosyaTarafListesiWithTarafRol {islemTuru:71}` → dosyadaki ARACI KİŞİ KURUM tarafları; maaş veren kurum bunlardan.
//!   4. İşveren yoksa ve kullanıcı plan kutusunda AÇIKÇA onayladıysa (kullanıcı: "sorgusuz sualsiz taraf ekleme olmasın")
//!      aracı kurum olarak eklenir. Adres sırası (kullanıcı kararı): e-tebligat adresi varsa o; yoksa tüzel kişide MERSİS,
//!      gerçek kişide MERNİS adresi. Tüzel: `kurumSorgula {vergiNo}` → `eTebligatSorgula {vergiNo}` → (yoksa)
//!      `get_kurum_mersis_adresi {mersisNo, vergiNo}`. Gerçek: `kisiSorgula {tcKimlikNo}` (ölüm kaydı varsa eklenmez) →
//!      `eTebligatSorgula {tcKimlikNo}` → (yoksa) `mtsMernisAdresiKontrol_brd {tcKimlikNo}` + "MERNİS adresi kullan".
//!      Portal gibi (1.12.2026 düzeltmesi; İzmir 10. İcra 2024/9001'de aracı kişi T.C. kimliksiz ve adressiz eklendi):
//!      kişi sorgusu `{tcKimlikNo, tarafSifati: 71}`; `mernisAdresiKullan` alanına MERNİS sorgusunun YANITI olduğu gibi
//!      konur (portalın adres bileşeni `sendDataToParentFunction(adresler, mernisYaniti)`; önceden yalnız `true`
//!      gidiyordu); kişi kaydında T.C. kimlik no yoksa sorgulanan numara yazılır.
//!      Kayıt: `avukatPortalDosyaTarafKaydet` (çok parçalı: dosyaId, uyapIslemTur 1, TarafList). Sonra 3. adım yinelenir.
//!      İşverenin VKN'si ya da TC kimlik no'su yoksa eklenmez (ad aramasıyla yanlış kurum eklenebilir).
//!   5. `getIcraTalepEvrakHazirla.uyap` (UDF) → e-imza → `avukatIcraTalepEvrakiGonder.ajx` (evrak türü "Haciz Talebi",
//!      talepGrupId 0, tutar = masraf, ödeme tipi 7 "e-barobirlik kart": hesap / SMS istemez; kullanıcı kararı).
//! Her deneme `haciz_talebi_gonderim`e yazılır. Gönderim (yazma) yeniden denenmez.

use chrono::Local;
use serde_json::{json, Value};

use crate::icra_guncelle::{dosya_istegi_at, kimlik_bayat_mi, kimlik_yenile, vt, Tarama, Uyap, AG_ONEKI, BORCLU_LISTESI};
use crate::icra_haciz_varlik::{isveren_anahtari, isveren_es};
use crate::icra_kesinlestirme::{eslesir, html_temizle, kisalt, kisi_kurum_id, neden, udf_mu, BizimBorclu, TALEP_GONDER, TALEP_HAZIRLA, TALEP_LISTESI};
use crate::icra_tebligat as teb;

pub const ARACI_LISTESI: &str = "getDosyaTarafListesiWithTarafRol.ajx";
pub const TARAF_KAYDET: &str = "avukatPortalDosyaTarafKaydet.ajx";
pub const KURUM_SORGULA: &str = "kurumSorgula.ajx";
pub const KISI_SORGULA: &str = "kisiSorgula.ajx";
pub const E_TEBLIGAT: &str = "eTebligatSorgula.ajx";
pub const MERSIS_ADRESI: &str = "get_kurum_mersis_adresi.ajx";
pub const MERNIS_ADRESI: &str = "mtsMernisAdresiKontrol_brd.ajx";
pub const MAAS_TALEP_KODU: i64 = 1;
pub const ARACI_ROL: i64 = 71;
pub const HACIZ_TALEP_GRUBU: &str = "0";
pub const HACIZ_EVRAK_TURU: &str = "ICR_AVUKAT_PORTAL_HACIZ_TALEP";
pub const ODEME_E_BAROBIRLIK: &str = "7";

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// İstek: borçlu (dosya_taraf kimliği), işveren anahtarı (`maas_haczi` çıktısındaki `anahtar`), aracı kurum eklensin mi.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct MaasIstegi {
    pub bag: i64,
    pub isveren: String,
    pub taraf_ekle: bool,
}

pub fn istek_coz(v: &Value) -> Result<Option<MaasIstegi>, String> {
    if v.is_null() {
        return Ok(None);
    }
    let bag = v["bag"].as_i64().filter(|b| *b > 0).ok_or("Maaş haczi: borçlu seçilmedi.")?;
    let isveren = teb::metin(v, "isveren").trim().to_string();
    if isveren.is_empty() || isveren.chars().count() > 60 {
        return Err("Maaş haczi: işveren seçilmedi.".into());
    }
    Ok(Some(MaasIstegi { bag, isveren, taraf_ekle: v["taraf_ekle"].as_bool().unwrap_or(false) }))
}

/// Veritabanındaki işveren (kişi düzeyindeki rehberden).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Isveren {
    pub unvan: String,
    pub anahtar: String,
    pub vergi: String,
    pub tckn: String,
    pub kamu: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Sonuc {
    Gonderildi(String),
    Red(String),
    Engel(String),
    Belirsiz(String),
}

// ── Saf yardımcılar (testli) ─────────────────────────────────────────────────────────────────────

fn rakam(s: &str) -> String {
    s.chars().filter(|c| c.is_ascii_digit()).collect()
}

/// Vergi numarası (10 hane). UYAP / SGK numarayı sayı olarak verdiğinde baştaki sıfır düşer ("0910505472" → "910505472");
/// 9 haneli numaraya sıfır eklenir, sağlama hanesi tutarsa kullanılır (kullanıcı 14.12.2026). Geçersizse boş döner.
pub fn vkn(s: &str) -> String {
    let r = rakam(s);
    let r = if r.len() == 9 { format!("0{r}") } else { r };
    if r.len() == 10 && vkn_gecerli(&r) { r } else { String::new() }
}

fn vkn_gecerli(v: &str) -> bool {
    let d: Vec<u32> = v.chars().filter_map(|c| c.to_digit(10)).collect();
    if d.len() != 10 {
        return false;
    }
    let mut top = 0;
    for (i, &x) in d.iter().take(9).enumerate() {
        let t = (x + 10 - (i as u32 + 1)) % 10;
        top += if t == 9 { 9 } else { (t * 2u32.pow(9 - i as u32)) % 9 };
    }
    (10 - top % 10) % 10 == d[9]
}

/// Dosyadaki aracı kurumlar içinde işveren: kurum bilgisindeki VKN (gerçek kişide T.C. kimlik no) ya da unvan eşleşmesi
/// (`isveren_es`). UYAP VKN'yi `kisiKurumBilgileriDVO.kurumDVO.vergiNo` içinde verir (14.12.2026: eklenen kooperatif,
/// VKN yalnız üst katmanda arandığı ve SGK unvanı kısaltılmış olduğu için bulunamadı).
pub fn araci_bul<'a>(liste: &'a [Value], isv: &Isveren) -> Option<&'a Value> {
    let vkn = vkn(&isv.vergi);
    let tc = rakam(&isv.tckn);
    liste.iter().find(|x| {
        let k = &x["kisiKurumBilgileriDVO"];
        let kurumlar = [&k["kurumDVO"], &k["kurumTumDVO"], &x["kurumDVO"], &x["kurumTumDVO"], k, *x];
        let vkn_tutar = !vkn.is_empty() && kurumlar.iter().any(|d| self::vkn(&teb::metin(d, "vergiNo")) == vkn);
        let kisiler = [&k["kisiTumDVO"], &k["kisiDVO"], &x["kisiTumDVO"]];
        let tc_tutar = tc.len() == 11 && kisiler.iter().any(|d| rakam(&teb::metin(d, "tcKimlikNo")) == tc);
        let adlar = [teb::metin(x, "tarafAdi"), teb::metin(&k["kurumDVO"], "kurumAdi"), teb::metin(&k["kurumTumDVO"], "kurumAdi")];
        vkn_tutar || tc_tutar || adlar.iter().any(|ad| isveren_es(&isveren_anahtari(ad), &isv.anahtar))
    })
}

/// Portalın talep listesine eklediği satır (main.js "Maaş Haciz Talebi" bileşeni; çalışan borçlu).
pub fn talep_satiri(tur: &Value, kurum_adi: &str, kurum_id: &Value, kamu: bool) -> Value {
    let mut r = tur.clone();
    r["kurumAdi"] = json!(kurum_adi);
    r["kurumId"] = kurum_id.clone();
    r["calismaDurumu"] = json!(if kamu { 0 } else { 1 });
    r["calismaDurumuText"] = json!(if kamu { "Çalışan Kamu" } else { "Çalışan Özel" });
    r["maasininBirBoluDordu"] = json!(true);
    r["alacaklarininTamami"] = json!(true);
    r["emekliIkramiyeHaczi"] = json!(false);
    r["nafaka"] = json!(false);
    r["nafakaTutari"] = json!("");
    r["aciklama"] = json!("");
    r["masraf"] = tur.get("talepMasrafi").cloned().unwrap_or(json!(0));
    r["fields"] = json!([{"id": "kurumAdi", "title": "Kurum Adı"}, {"id": "calismaDurumuText", "title": "Çalışma Durumu"},
        {"id": "maasininBirBoluDordu", "title": "Maaşının 1/4 ü"}, {"id": "alacaklarininTamami", "title": "Tazminatlarının, Sosyal Hak ve Alacaklarının Tamamı"},
        {"id": "emekliIkramiyeHaczi", "title": "Emekli İkramiyesinin Haczi"}, {"id": "nafakaTutari", "title": "Nafaka İse Aylık Nafaka Tutarı"},
        {"id": "aciklama", "title": "Açıklama"}]);
    r["iconGosterilecekAlanlar"] = json!(["maasininBirBoluDordu", "alacaklarininTamami", "emekliIkramiyeHaczi"]);
    r["moneyFormatlanacaklar"] = json!(["nafakaTutari"]);
    r["id"] = json!(0);
    r
}

pub fn masraf(tur: &Value) -> f64 {
    let m = &tur["talepMasrafi"];
    m.as_f64().or_else(|| m.as_str().and_then(|s| s.trim().replace(',', ".").parse().ok())).unwrap_or(0.0)
}

pub(crate) fn tutar_metni(m: f64) -> String {
    if m.fract() == 0.0 { format!("{}", m as i64) } else { format!("{m}") }
}

const ARACI_SIFATI: &str = r#"{"rolID":71,"rolAdi":"ARACI KİŞİ KURUM","davaliDavaciGrubu":"N","tarafTab":"1"}"#;

/// Yanıttaki ilk nesne (dizi ya da tek nesne).
pub fn ilk_nesne(v: &Option<Value>) -> Option<Value> {
    match v {
        Some(Value::Array(a)) => a.iter().find(|x| x.is_object()).cloned(),
        Some(x) if x.is_object() && x.get("error").is_none() && x.get("errorCode").is_none() => Some(x.clone()),
        _ => None,
    }
}

/// e-tebligat adresi (yoksa boş).
pub fn e_tebligat_adresi(v: &Option<Value>) -> Option<Value> {
    let x = v.as_ref()?;
    let a = x.get("eTebligatAdresi")?;
    let dolu = match a {
        Value::String(s) => !s.trim().is_empty(),
        Value::Null => false,
        _ => true,
    };
    dolu.then(|| x.clone())
}

/// MERSİS adresi yanıtından portalın adres satırı (ilKodu 0 ise adres yok).
pub fn mersis_adres_satiri(m: &Value) -> Option<Value> {
    let il = m.get("ilKodu")?;
    let sifir = il.as_i64() == Some(0) || il.as_str().map(str::trim) == Some("0") || il.is_null();
    if sifir {
        return None;
    }
    Some(json!({"ilKodu": m["ilKodu"], "ilAdi": m["ilAdi"], "ilceKodu": m["ilceKodu"], "ilceAdi": m["ilceAdi"], "adres": m["adres"],
                "adresTuru": m["adresTuru"], "adresTuruAciklama": m.get("adresTuruAciklama").filter(|x| !x.is_null()).cloned().unwrap_or(json!("Mersis Adresi")),
                "postaKodu": m["postaKodu"], "id": 0, "isSelected": true}))
}

/// MERNİS adresi var mı (`mtsMernisAdresiKontrol_brd`: true / sayı / nesne; 0 / false yok).
pub fn mernis_var(v: &Option<Value>) -> bool {
    match v {
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_some_and(|x| x != 0.0),
        Some(Value::String(s)) => !matches!(s.trim(), "" | "0" | "false"),
        Some(Value::Object(o)) => o.get("error").is_none() && o.get("errorCode").is_none(),
        _ => false,
    }
}

/// Adres seçimi: (adresList, adresBilgisi, eTebligatAdresiKullan, mernisAdresiKullan, adres türü). `mernisAdresiKullan`
/// portaldaki gibi MERNİS sorgusunun yanıtıdır (kullanılmıyorsa `false`).
pub type Adres = (Option<Value>, Option<Value>, bool, Value, &'static str);

/// Aracı kurum kaydı (main.js taraf formu, "Taraf Ekle"). `temel`: kurumSorgula / kisiSorgula nesnesi.
pub fn taraf_kaydi(kurum: bool, temel: &Value, adres: &Adres, id: &str) -> Value {
    let mut tb = temel.clone();
    tb["cepTelefonu"] = json!("05");
    let ad = if kurum {
        teb::metin(&tb, "kurumAdi")
    } else {
        if tb.get("yabanciUyruklumu").is_none() {
            tb["yabanciUyruklumu"] = json!(false);
        }
        if tb.get("uyruk").is_none() {
            tb["uyruk"] = json!(1);
        }
        format!("{} {}", teb::metin(&tb, "adi"), teb::metin(&tb, "soyadi")).trim().to_string()
    };
    let sorgu_turu = if kurum {
        json!(0)
    } else if tb.get("kisiKurumID").is_none_or(Value::is_null) {
        let tc = tb.get("tcKimlikNo").cloned().unwrap_or(Value::Null);
        tb["kisiKurumID"] = tc;
        json!(1)
    } else {
        tb.get("sorguTuru").cloned().unwrap_or(json!(1))
    };
    let mut t = json!({
        "id": id, "tarafSifati": serde_json::from_str::<Value>(ARACI_SIFATI).unwrap_or(Value::Null), "sorguTuru": sorgu_turu,
        "tarafTuru": if kurum { "KURUM" } else { "KISI" }, "isVekil": false, "tarafAdi": ad, "temelBilgileri": tb,
        "sucBilgisi": [], "tazminatBilgisi": [], "mernisAdresiKullan": adres.3.clone(), "eTebligatAdresiKullan": adres.2,
    });
    if let Some(l) = &adres.0 {
        t["adresList"] = l.clone();
    }
    if let Some(b) = &adres.1 {
        t["adresBilgisi"] = b.clone();
    }
    t
}

/// Gönderim alanları (portalın evrak yükleme bileşeninin gönderdiği biçimde).
pub(crate) fn gonderim_alanlari(uyap_id: &str, kkid: i64, tutar: f64, bilgiler: &str, imzali_ad: &str, imzali: Vec<u8>) -> Vec<(String, Option<String>, Vec<u8>)> {
    gonderim_alanlari_grup(HACIZ_TALEP_GRUBU, uyap_id, kkid, tutar, bilgiler, imzali_ad, imzali)
}

/// Talep grubunun evrak türü ve etiketi (portalın talep sepeti: 0 haciz, 1 tebligat, 2 genel).
pub fn grup_evraki(grup: &str) -> (&'static str, &'static str) {
    match grup {
        "1" => ("ICR_AVUKAT_PORTAL_TEBLIGAT_TALEP", "Tebligat Talebi"),
        "2" => ("ICR_AVUKAT_PORTAL_GENEL_TALEP", "Genel Talebi"),
        _ => (HACIZ_EVRAK_TURU, "Haciz Talebi"),
    }
}

/// Gönderim alanları, talep grubuna göre (`talepGrupId` ve evrak türü).
pub(crate) fn gonderim_alanlari_grup(grup: &str, uyap_id: &str, kkid: i64, tutar: f64, bilgiler: &str, imzali_ad: &str, imzali: Vec<u8>) -> Vec<(String, Option<String>, Vec<u8>)> {
    let (evrak_turu, etiket) = grup_evraki(grup);
    let simdi = chrono::Utc::now().timestamp_millis();
    let tur = json!({
        "tur": evrak_turu, "label": etiket, "mandatory": true, "max": 1, "ekEvrakMax": 2, "sablonTurKodu": "",
        "acceptTypeList": [".udf", ".UDF"],
        "ekEvrakAcceptTypeList": [".udf", ".pdf", ".jpg", ".jpeg", ".png", ".tif", ".tiff", ".UDF", ".PDF", ".JPG", ".JPEG", ".PNG", ".TIF", ".TIFF"]
    });
    let item = json!({
        "id": simdi, "evrakTuruOptionDVO": tur, "tur": evrak_turu, "turAciklama": etiket, "mandatory": true,
        "file": {}, "path": format!("C:/fakepath/{imzali_ad}"), "kullaniciEvrakAciklama": "", "parentId": -1,
        "isVekalet": false, "isVekaletBilgiFormu": false, "fileId": 1
    });
    let metin = |a: &str, v: String| (a.to_string(), None, v.into_bytes());
    let mut l = vec![
        ("file_1".into(), Some(imzali_ad.to_string()), imzali),
        metin("items", Value::Array(vec![item]).to_string()),
        metin("dosyaId", uyap_id.to_string()),
        metin("kisiKurumId", kkid.to_string()),
        metin("tutar", tutar_metni(tutar)),
        metin("talepGrupId", grup.into()),
        metin("talepBilgileri", bilgiler.to_string()),
    ];
    if tutar > 0.0 {
        // Portal: JSON.stringify(null) ve FormData.append(null) → "null"; e-barobirlik kartta hesap / SMS yok.
        l.push(metin("vakifbankHesapBilgileri", "null".into()));
        l.push(metin("vakifbankOdemeIstekBilgileri", "null".into()));
        l.push(metin("smsSifre", "null".into()));
        l.push(metin("odemeTipi", ODEME_E_BAROBIRLIK.into()));
    }
    l
}

// ── Veritabanı ───────────────────────────────────────────────────────────────────────────────────

fn bilgiler_oku<C: postgres::GenericClient>(c: &mut C, dosya: i64, ist: &MaasIstegi) -> Result<(BizimBorclu, Isveren, String), String> {
    let borclu = crate::icra_kesinlestirme::dosya_borclulari(c, dosya)?.into_iter().find(|b| b.bag == ist.bag).ok_or("Borçlu bu dosyada bulunamadı.")?;
    let dosya_no: String = c.query_one("SELECT dosya_no FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.get(0);
    let mut bulunan = None;
    for r in c
        .query(
            "SELECT i.unvan, i.vergi_no, i.tur, bi.kapsam,
                    COALESCE((SELECT c.isveren_tckn FROM sorgu_sgk_calisma c WHERE c.isveren_id = i.id AND c.isveren_tckn <> '' ORDER BY c.id DESC LIMIT 1), '')
               FROM dosya_taraf x JOIN borclu_isveren bi ON bi.taraf_id = x.taraf_id JOIN isveren i ON i.id = bi.isveren_id
              WHERE x.id = $1 ORDER BY bi.son_gorulme DESC",
            &[&ist.bag],
        )
        .map_err(hata)?
    {
        let unvan: String = r.get(0);
        let anahtar = isveren_anahtari(&unvan);
        if anahtar.chars().take(40).collect::<String>() == ist.isveren {
            bulunan = Some(Isveren {
                unvan,
                anahtar,
                vergi: r.get(1),
                tckn: r.get(4),
                kamu: r.get::<_, String>(2) == "kamu" || r.get::<_, String>(3) == "4C",
            });
            break;
        }
    }
    Ok((borclu, bulunan.ok_or("İşveren borçlunun işveren kayıtlarında bulunamadı.")?, dosya_no))
}

// ── UYAP adımları ────────────────────────────────────────────────────────────────────────────────

/// İşveren aracı kurum olarak eklenir. Döner: (sonuç, adres türü). Dış hata: ağ / iptal.
async fn araci_ekle<U: Uyap>(t: &Tarama, u: &U, uyap_id: &str, isv: &Isveren) -> Result<Result<&'static str, Sonuc>, String> {
    use Sonuc::*;
    let vkn = vkn(&isv.vergi);
    let tc = rakam(&isv.tckn);
    let id = format!("{:x}", chrono::Utc::now().timestamp_millis());
    let (kurum, temel, sorgu_govde) = if vkn.len() == 10 {
        t.mesaj_yaz(format!("{}: kurum UYAP'ta vergi numarasıyla sorgulanıyor…", isv.unvan));
        let k = ilk_nesne(&u.post(KURUM_SORGULA, json!({"vergiNo": vkn})).await?);
        let Some(k) = k else { return Ok(Err(Engel(format!("UYAP'ta bu vergi numarasıyla kurum bulunamadı ({vkn})")))) };
        if teb::metin(&k, "faaliyetDurumu") == "3" && k.get("detsisNo").is_none_or(Value::is_null) {
            return Ok(Err(Engel("kurumun durumu TERKİN EDİLMİŞ görünüyor; eklenmedi".into())));
        }
        (true, k, json!({"vergiNo": vkn}))
    } else if tc.len() == 11 {
        t.mesaj_yaz(format!("{}: işveren (gerçek kişi) UYAP'ta T.C. kimlik numarasıyla sorgulanıyor…", isv.unvan));
        let k = ilk_nesne(&u.post(KISI_SORGULA, json!({"tcKimlikNo": tc, "tarafSifati": ARACI_ROL})).await?);
        let Some(mut k) = k else { return Ok(Err(Engel("UYAP'ta işverenin T.C. kimlik numarasıyla kişi bulunamadı".into()))) };
        if rakam(&teb::metin(&k, "tcKimlikNo")) != tc {
            k["tcKimlikNo"] = json!(tc);
        }
        if k["olumKaydi"].as_bool().unwrap_or(false) {
            return Ok(Err(Engel("işveren kişinin ölüm kaydı var; aracı kurum olarak eklenmedi".into())));
        }
        (false, k, json!({"tcKimlikNo": tc}))
    } else {
        return Ok(Err(Engel(
            "işverenin vergi numarası ya da T.C. kimlik numarası SGK kaydında yok; yanlış kurum eklenmesin diye program eklemedi. İşvereni UYAP'ta \"Taraf Ekle\" ile aracı kişi / kurum olarak ekleyip yeniden deneyin".into(),
        )));
    };
    // Adres: e-tebligat → (yoksa) tüzel MERSİS / gerçek MERNİS.
    t.mesaj_yaz(format!("{}: e-tebligat adresi sorgulanıyor…", isv.unvan));
    let et = e_tebligat_adresi(&u.post(E_TEBLIGAT, sorgu_govde.clone()).await?);
    let adres: Adres = if let Some(et) = et {
        let b = et["eTebligatAdresi"].clone();
        (Some(et), Some(b), true, json!(false), "e_tebligat")
    } else if kurum {
        t.mesaj_yaz(format!("{}: e-tebligat adresi yok, MERSİS adresi sorgulanıyor…", isv.unvan));
        let m = u.post(MERSIS_ADRESI, json!({"mersisNo": teb::metin(&temel, "mersisNo"), "vergiNo": vkn})).await?;
        match m.as_ref().and_then(mersis_adres_satiri) {
            Some(a) => (Some(json!([a.clone()])), Some(a), false, json!(false), "mersis"),
            None => return Ok(Err(Engel("kurumun e-tebligat ve MERSİS adresi bulunamadı; eklenmedi".into()))),
        }
    } else {
        t.mesaj_yaz(format!("{}: e-tebligat adresi yok, MERNİS adresi sorgulanıyor…", isv.unvan));
        let yanit = u.post(MERNIS_ADRESI, json!({"tcKimlikNo": tc})).await?;
        if mernis_var(&yanit) {
            (None, None, false, yanit.unwrap_or(json!(true)), "mernis")
        } else {
            return Ok(Err(Engel("işverenin e-tebligat ve MERNİS adresi bulunamadı; eklenmedi".into())));
        }
    };
    let kayit = taraf_kaydi(kurum, &temel, &adres, &id);
    t.mesaj_yaz(format!("{}: dosyaya aracı kişi / kurum olarak ekleniyor…", isv.unvan));
    let alanlar = vec![
        ("dosyaId".to_string(), None, uyap_id.as_bytes().to_vec()),
        ("uyapIslemTur".to_string(), None, MAAS_TALEP_KODU.to_string().into_bytes()),
        ("TarafList".to_string(), None, Value::Array(vec![kayit]).to_string().into_bytes()),
    ];
    match u.yukle(TARAF_KAYDET, alanlar).await {
        Ok(Some(v)) if teb::metin(&v, "type") == "success" => Ok(Ok(adres.4)),
        Ok(v) => {
            let m = v.as_ref().map(|v| html_temizle(&teb::metin(v, "message"))).filter(|m| !m.is_empty()).unwrap_or_else(|| neden(&v));
            Ok(Err(Red(format!("UYAP aracı kurum eklemeyi kabul etmedi: {m}"))))
        }
        Err(e) if e.starts_with(AG_ONEKI) => Ok(Err(Belirsiz(format!("aracı kurum eklenirken bağlantı koptu: {}", e.trim_start_matches(AG_ONEKI))))),
        Err(e) => Err(e),
    }
}

/// Talebi hazırlar ve gönderir. Döner: (sonuç, aracı kurum eklendi mi, adres türü, tutar). Dış hata: ağ (okumada), iptal, e-imza.
async fn gonder<U: Uyap>(
    t: &Tarama,
    u: &U,
    dosya: i64,
    uyap_id: &mut String,
    dosya_no: &str,
    borclu: &BizimBorclu,
    isv: &Isveren,
    taraf_ekle: bool,
) -> Result<(Sonuc, bool, &'static str, Option<f64>), String> {
    use Sonuc::*;
    let mut eklendi = false;
    let mut adres_turu = "";
    // 1) Borçlunun UYAP kimliği.
    t.mesaj_yaz(format!("{}: borçlu listesi alınıyor…", borclu.ad));
    let liste = match dosya_istegi_at(t, u, BORCLU_LISTESI, dosya, uyap_id, json!({})).await? {
        Some(Value::Array(a)) => a,
        v => return Ok((Red(format!("UYAP borçlu listesi alınamadı ({})", neden(&v))), false, "", None)),
    };
    let adaylar: Vec<&Value> = liste.iter().filter(|r| r.is_object() && eslesir(borclu, r)).collect();
    let kkid = match adaylar.as_slice() {
        [r] => match kisi_kurum_id(r) {
            Some(k) => k,
            None => return Ok((Engel("UYAP borçlu kaydında kişi / kurum kimliği yok".into()), false, "", None)),
        },
        [] => return Ok((Engel("borçlu UYAP'ın borçlu listesinde eşleşmedi".into()), false, "", None)),
        _ => return Ok((Engel("UYAP'ın borçlu listesinde bu borçluya birden çok kayıt uyuyor".into()), false, "", None)),
    };
    // 2) Talep türü.
    let v = dosya_istegi_at(t, u, TALEP_LISTESI, dosya, uyap_id, json!({"islemTuru": "haciz"})).await?;
    let tur = match &v {
        Some(Value::Array(a)) => a.iter().find(|x| x["talepKodu"].as_i64() == Some(MAAS_TALEP_KODU)).cloned(),
        _ => return Ok((Red(format!("UYAP haciz talep türleri alınamadı ({})", neden(&v))), false, "", None)),
    };
    let Some(tur) = tur else {
        return Ok((Engel("UYAP'ın haciz talep listesinde “Maaş Haczi Talebi” yok (dosya durumu izin vermiyor)".into()), false, "", None));
    };
    let tutar = masraf(&tur);
    // 3) Maaş veren kurum: dosyadaki aracı kişi / kurum.
    let mut araci = match dosya_istegi_at(t, u, ARACI_LISTESI, dosya, uyap_id, json!({"islemTuru": ARACI_ROL})).await? {
        Some(Value::Array(a)) => a,
        v => return Ok((Red(format!("dosyadaki aracı kişi / kurumlar alınamadı ({})", neden(&v))), false, "", Some(tutar))),
    };
    if araci_bul(&araci, isv).is_none() {
        if !taraf_ekle {
            return Ok((
                Engel("işveren dosyada aracı kişi / kurum olarak kayıtlı değil. Plan kutusunda \"işvereni aracı kurum olarak ekle\" seçilirse program ekler".into()),
                false,
                "",
                Some(tutar),
            ));
        }
        match araci_ekle(t, u, uyap_id, isv).await? {
            Ok(a) => {
                eklendi = true;
                adres_turu = a;
            }
            // UYAP "Bu Taraf Dosyada Zaten Kayıtlı" derse işveren dosyada var demektir: liste yeniden alınıp eşleştirilir.
            Err(Red(m)) if m.to_lowercase().contains("zaten kay") => {}
            Err(s) => return Ok((s, false, "", Some(tutar))),
        }
        araci = match dosya_istegi_at(t, u, ARACI_LISTESI, dosya, uyap_id, json!({"islemTuru": ARACI_ROL})).await? {
            Some(Value::Array(a)) => a,
            v => return Ok((Red(format!("işveren eklendi ama aracı kurum listesi yeniden alınamadı ({})", neden(&v))), eklendi, adres_turu, Some(tutar))),
        };
    }
    let Some(kurum) = araci_bul(&araci, isv).cloned() else {
        return Ok((Red("işveren eklendi ama aracı kurum listesinde görünmüyor".into()), eklendi, adres_turu, Some(tutar)));
    };
    let kurum_id = kurum.get("guncelKisiKurumId").cloned().unwrap_or(Value::Null);
    let kurum_adi = teb::metin(&kurum, "tarafAdi");
    let bilgiler = Value::Array(vec![talep_satiri(&tur, &kurum_adi, &kurum_id, isv.kamu)]).to_string();
    // 4) Talep evrakı (UDF). Kimlik bayatsa yenilenip bir kez tekrarlanır.
    t.mesaj_yaz(format!("{}: maaş haczi talep evrakı hazırlanıyor…", borclu.ad));
    let govde = |id: &str| json!({"dosyaId": id, "filename": dosya_no, "kisiKurumId": kkid, "talepBilgileri": bilgiler});
    let (mut st, mut udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
    if !udf_mu(st, &udf) && kimlik_bayat_mi(&String::from_utf8_lossy(&udf)) {
        if let Some(yeni) = kimlik_yenile(t, u, dosya, uyap_id).await? {
            *uyap_id = yeni;
            (st, udf) = u.post_ham(TALEP_HAZIRLA, govde(uyap_id)).await?;
        }
    }
    if !udf_mu(st, &udf) {
        return Ok((Red(format!("UYAP talep evrakını hazırlamadı (HTTP {st}): {}", kisalt(&udf))), eklendi, adres_turu, Some(tutar)));
    }
    let metin = crate::udf_oku::oku(&udf).map(|x| x.metin).unwrap_or_else(|| String::from_utf8_lossy(&udf).into_owned());
    if !teb::tr_kucuk(&metin).contains("maas") {
        return Ok((Red("UYAP'ın hazırladığı evrakta maaş haczi metni görünmüyor; gönderilmedi".into()), eklendi, adres_turu, Some(tutar)));
    }
    // 5) E-imza (hata kart / PIN sorunudur: iş durur).
    let ad = format!("{}_Maas_Haczi_Talebi", dosya_no.replace(['/', '\\'], "_"));
    t.mesaj_yaz(format!("{}: talep e-imzayla imzalanıyor…", borclu.ad));
    let imzali = u.imzala(udf, format!("{ad}.udf")).await.map_err(|e| format!("{e}. Maaş haczi talebi gönderilmedi."))?;
    // 6) Gönderim (yazma; yeniden denenmez).
    t.mesaj_yaz(format!("{}: maaş haczi talebi gönderiliyor ({} TL, e-barobirlik kart)…", borclu.ad, tutar_metni(tutar)));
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
    Ok((s, eklendi, adres_turu, Some(tutar)))
}

/// Tek dosya işinin maaş haczi adımı. Sonuç `haciz_talebi_gonderim`e yazılır, rapora ve bitiş mesajına geçer.
pub(crate) async fn adim<U: Uyap>(t: &Tarama, u: &U, dosya: i64, uyap_id: &mut String, etiket: &str, ist: &MaasIstegi) -> Result<(), String> {
    let i2 = ist.clone();
    let (borclu, isv, dosya_no) = vt(move |c| bilgiler_oku(c, dosya, &i2)).await?;
    t.asama("maas", 1);
    let sonuc = gonder(t, u, dosya, uyap_id, &dosya_no, &borclu, &isv, ist.taraf_ekle).await;
    let (s, eklendi, adres, tutar) = match &sonuc {
        Ok(x) => x.clone(),
        Err(e) => (Sonuc::Engel(e.clone()), false, "", None),
    };
    let (kod, mesaj) = match &s {
        Sonuc::Gonderildi(m) => ("gonderildi", m.clone()),
        Sonuc::Red(m) => ("red", m.clone()),
        Sonuc::Engel(m) => ("engel", m.clone()),
        Sonuc::Belirsiz(m) => ("belirsiz", m.clone()),
    };
    let yazan = t.yapan();
    let (bag, unvan, anahtar, m2) = (borclu.bag, isv.unvan.clone(), isv.anahtar.clone(), mesaj.clone());
    vt(move |c| {
        c.execute(
            "INSERT INTO haciz_talebi_gonderim (dosya_id, dosyataraf_id, kalem, konu, konu_anahtari, sonuc, mesaj, tutar, taraf_eklendi, adres_turu, yazan)
             VALUES ($1, $2, 'maas', $3, $4, $5, $6, ($7::float8)::numeric(12,2), $8, $9, $10)",
            &[&dosya, &bag, &unvan, &anahtar, &kod, &m2, &tutar, &eklendi, &adres, &yazan],
        )
        .map(|_| ())
        .map_err(hata)
    })
    .await?;
    let ek = if eklendi {
        format!(" İşveren dosyaya aracı kişi / kurum olarak eklendi (adres: {}).", match adres { "e_tebligat" => "e-tebligat", "mersis" => "MERSİS", "mernis" => "MERNİS", x => x })
    } else {
        String::new()
    };
    let ozet = match &s {
        Sonuc::Gonderildi(m) => format!("✔ {etiket}: {} işverenine maaş haczi talebi gönderildi{}.{ek}{}",
            isv.unvan, tutar.map(|x| format!(" ({} TL, e-barobirlik kart)", tutar_metni(x))).unwrap_or_default(), if m.is_empty() { String::new() } else { format!(" UYAP: {m}") }),
        Sonuc::Red(m) => format!("✘ {etiket}: maaş haczi talebi gönderilemedi — {m}.{ek}"),
        Sonuc::Engel(m) => format!("✘ {etiket}: maaş haczi talebi gönderilmedi — {m}.{ek}"),
        Sonuc::Belirsiz(m) => format!("? {etiket}: gönderim sırasında bağlantı koptu ({m}); talebin UYAP'a ulaşıp ulaşmadığı bilinmiyor — evrak listesinden kontrol edin.{ek}"),
    };
    {
        let mut g = t.inner.lock().unwrap();
        g.rapor.push(ozet.clone());
        g.maas_sonuc = ozet.trim_start_matches(['✔', '✘', '?', ' ']).to_string();
    }
    match sonuc {
        Err(e) => Err(e),
        Ok(_) => Ok(()),
    }
}

/// Bu dosyada işverene programdan gönderilmiş son maaş haczi talebi (gün, sonuç): `maas_haczi` okuması için.
pub fn son_gonderimler<C: postgres::GenericClient>(c: &mut C, dosya: i64) -> Result<Vec<(i64, String, chrono::NaiveDate, String, String)>, String> {
    Ok(c
        .query(
            "SELECT coalesce(dosyataraf_id, 0), konu_anahtari, (zaman AT TIME ZONE 'Europe/Istanbul')::date, sonuc, mesaj FROM haciz_talebi_gonderim
              WHERE dosya_id = $1 AND kalem = 'maas' ORDER BY zaman DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
        .collect())
}

pub fn bugun() -> chrono::NaiveDate {
    Local::now().date_naive()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vkn_bastaki_sifir() {
        assert_eq!(vkn("910505472"), "0910505472");
        assert_eq!(vkn("7810360693"), "7810360693");
        assert_eq!(vkn("910505473"), "");
        assert_eq!(vkn("12345"), "");
        assert_eq!(vkn(""), "");
    }

    fn isv(unvan: &str, vergi: &str) -> Isveren {
        Isveren { unvan: unvan.into(), anahtar: isveren_anahtari(unvan), vergi: vergi.into(), ..Default::default() }
    }

    #[test]
    fn araci_eslesmesi() {
        let l = vec![json!({"tarafAdi": "ESKİ İŞVEREN A.Ş.", "guncelKisiKurumId": 1}),
                     json!({"tarafAdi": "ÖRNEK GIDA SAN. VE TİC. LTD. ŞTİ.", "guncelKisiKurumId": 2}),
                     json!({"tarafAdi": "FARKLI AD", "guncelKisiKurumId": 3, "kisiKurumBilgileriDVO": {"vergiNo": "1234567890"}})];
        assert_eq!(araci_bul(&l, &isv("ÖRNEK GIDA SANAYİ VE TİCARET LİMİTED ŞİRKETİ", "")).unwrap()["guncelKisiKurumId"], 2);
        assert_eq!(araci_bul(&l, &isv("BAŞKA UNVAN", "1234567890")).unwrap()["guncelKisiKurumId"], 3, "VKN eşleşmesi");
        assert!(araci_bul(&l, &isv("YENİ İŞVEREN LTD", "")).is_none());
        // UYAP'ın gerçek biçimi: VKN kurumDVO içinde; SGK unvanı kısaltılmış (14.12.2026).
        let l2 = vec![json!({"tarafAdi": "S.S. KALABAK KÖYÜ TARIMSAL KALKINMA KOOPERATİFİ", "guncelKisiKurumId": 7,
                             "kisiKurumBilgileriDVO": {"kisiKurumId": 7, "kurumDVO": {"kurumAdi": "S.S. KALABAK KÖYÜ TARIMSAL KALKINMA KOOPERATİFİ", "vergiNo": "7810360693"}}})];
        assert_eq!(araci_bul(&l2, &isv("S.S.KALABA K KÖYÜ TARIMSAL KALKINMA KOOP.", "7810360693")).unwrap()["guncelKisiKurumId"], 7);
        let l3 = vec![json!({"tarafAdi": "ASRINAY", "guncelKisiKurumId": 8, "kisiKurumBilgileriDVO": {"kurumDVO": {"vergiNo": 910505472}}})];
        assert!(araci_bul(&l3, &isv("BAŞKA AD", "0910505472")).is_some(), "sayı olarak gelen VKN, baştaki sıfır");
    }

    #[test]
    fn talep_satiri_portal_bicimi() {
        let tur = json!({"grupKodu": 0, "talepKodu": 1, "talepAdi": "Maaş Haczi Talebi", "talepMasrafi": 440, "className": "AvukatTalepMaasHacziDVO", "postaMasrafId": 6144});
        let r = talep_satiri(&tur, "ÖRNEK GIDA LTD.", &json!(987), false);
        assert_eq!((r["kurumId"].clone(), r["calismaDurumu"].clone(), r["calismaDurumuText"].clone(), r["masraf"].clone()), (json!(987), json!(1), json!("Çalışan Özel"), json!(440)));
        assert_eq!((r["maasininBirBoluDordu"].clone(), r["alacaklarininTamami"].clone(), r["emekliIkramiyeHaczi"].clone()), (json!(true), json!(true), json!(false)));
        assert_eq!(r["fields"].as_array().unwrap().len(), 7);
        assert_eq!(r["className"], "AvukatTalepMaasHacziDVO", "tür alanları korunur");
        assert_eq!(talep_satiri(&tur, "X İL MÜDÜRLÜĞÜ", &json!(1), true)["calismaDurumuText"], "Çalışan Kamu");
        assert_eq!(masraf(&tur), 440.0);
    }

    #[test]
    fn adres_sirasi_ve_taraf_kaydi() {
        // e-tebligat adresi varsa o.
        let et = e_tebligat_adresi(&Some(json!({"eTebligatAdresi": "1234-5678-0000", "ad": "X"})));
        assert!(et.is_some());
        assert!(e_tebligat_adresi(&Some(json!({"eTebligatAdresi": ""}))).is_none());
        assert!(e_tebligat_adresi(&Some(json!({"error": "yok"}))).is_none());
        // MERSİS: ilKodu 0 → adres yok.
        assert!(mersis_adres_satiri(&json!({"ilKodu": 0})).is_none());
        let m = mersis_adres_satiri(&json!({"ilKodu": 35, "ilAdi": "İZMİR", "ilceKodu": 1, "ilceAdi": "KONAK", "adres": "X MAH.", "adresTuru": "ADRTR00002", "postaKodu": "35000"})).unwrap();
        assert_eq!((m["adresTuruAciklama"].clone(), m["isSelected"].clone()), (json!("Mersis Adresi"), json!(true)));
        assert!(mernis_var(&Some(json!(true))) && mernis_var(&Some(json!(1))) && !mernis_var(&Some(json!(0))) && !mernis_var(&None));
        // Kurum kaydı (MERSİS adresiyle).
        let kurum = json!({"kurumAdi": "ÖRNEK GIDA LTD.", "vergiNo": "1234567890", "mersisNo": "0123", "kisiKurumID": 55});
        let k = taraf_kaydi(true, &kurum, &(Some(json!([m.clone()])), Some(m.clone()), false, json!(false), "mersis"), "abc");
        assert_eq!((k["tarafTuru"].clone(), k["sorguTuru"].clone(), k["tarafAdi"].clone(), k["tarafSifati"]["rolID"].clone()),
                   (json!("KURUM"), json!(0), json!("ÖRNEK GIDA LTD."), json!(71)));
        assert_eq!((k["mernisAdresiKullan"].clone(), k["eTebligatAdresiKullan"].clone(), k["temelBilgileri"]["cepTelefonu"].clone()), (json!(false), json!(false), json!("05")));
        assert_eq!(k["adresBilgisi"]["ilAdi"], "İZMİR");
        // Gerçek kişi (MERNİS adresi kullan): adres listesi yok.
        let kisi = json!({"adi": "AHMET", "soyadi": "YILMAZ", "tcKimlikNo": "11111111111", "kisiKurumID": 77, "sorguTuru": 1});
        // `mernisAdresiKullan` MERNİS sorgusunun yanıtıdır (portal gibi; 1.12.2026).
        let mernis = json!({"adres": "X MAH. 1 SK.", "ilKodu": 35});
        let p = taraf_kaydi(false, &kisi, &(None, None, false, mernis.clone(), "mernis"), "abc");
        assert_eq!((p["tarafTuru"].clone(), p["tarafAdi"].clone(), p["mernisAdresiKullan"].clone()), (json!("KISI"), json!("AHMET YILMAZ"), mernis));
        assert!(p.get("adresList").is_none() && p["temelBilgileri"]["yabanciUyruklumu"] == json!(false));
        // Kimliği sorgudan gelmeyen kişi: kisiKurumID = TC, sorguTuru 1.
        let p2 = taraf_kaydi(false, &json!({"adi": "A", "soyadi": "B", "tcKimlikNo": "22222222222"}), &(None, None, false, json!(true), "mernis"), "x");
        assert_eq!((p2["sorguTuru"].clone(), p2["temelBilgileri"]["kisiKurumID"].clone()), (json!(1), json!("22222222222")));
    }

    /// Bütün akış sahte UYAP ile: aracı kurum var / yok (onaysız: engel, yazma yok) / yok + onaylı (e-tebligat → MERSİS sırası).
    #[test]
    fn gonderim_akisi() {
        use crate::icra_guncelle::{Kapsam, Mod, SahteUyap};
        use std::sync::atomic::{AtomicBool, Ordering};
        use std::sync::Arc;
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let borclu = BizimBorclu { bag: 1, ad: "AHMET YILMAZ".into(), kimlikler: vec!["11111111110".into()] };
        let calis = |araci_var: bool, eteb: bool, isv: Isveren, taraf_ekle: bool| {
            let eklendi = Arc::new(AtomicBool::new(araci_var));
            let e2 = eklendi.clone();
            let u = SahteUyap::yeni(Box::new(move |uc: &str, _g: &Value| {
                Ok(Some(match uc {
                    BORCLU_LISTESI => json!([{"kisiKurumId": 501, "kisiTumDVO": {"tcKimlikNo": "11111111110", "adi": "AHMET", "soyadi": "YILMAZ"}}]),
                    TALEP_LISTESI => json!([{"grupKodu": 0, "talepKodu": 1, "talepAdi": "Maaş Haczi Talebi", "talepMasrafi": 440}]),
                    ARACI_LISTESI => if e2.load(Ordering::SeqCst) {
                        json!([{"tarafAdi": "ESKİ İŞVEREN A.Ş.", "guncelKisiKurumId": 7}, {"tarafAdi": "ÖRNEK GIDA SAN. VE TİC. LTD. ŞTİ.", "guncelKisiKurumId": 900}])
                    } else { json!([{"tarafAdi": "ESKİ İŞVEREN A.Ş.", "guncelKisiKurumId": 7}]) },
                    KURUM_SORGULA => json!([{"kurumAdi": "ÖRNEK GIDA SAN. VE TİC. LTD. ŞTİ.", "vergiNo": "1234567890", "mersisNo": "0123456789012345", "kisiKurumID": 900}]),
                    // Kişi sorgusu yanıtında T.C. kimlik no yok (2024/9001'deki durum).
                    KISI_SORGULA => json!([{"adi": "ÖRNEK", "soyadi": "GIDA", "kisiKurumID": null, "olumKaydi": false}]),
                    MERNIS_ADRESI => json!({"adres": "X MAH. 1 SK.", "ilKodu": 35, "ilAdi": "İZMİR"}),
                    E_TEBLIGAT => if eteb { json!({"eTebligatAdresi": "11111-22222-33333"}) } else { json!({}) },
                    MERSIS_ADRESI => json!({"ilKodu": 35, "ilAdi": "İZMİR", "ilceKodu": 1, "ilceAdi": "KONAK", "adres": "X MAH. 1 SK.", "adresTuru": "ADRTR00002", "postaKodu": "35000"}),
                    TARAF_KAYDET => { e2.store(true, Ordering::SeqCst); json!({"type": "success", "message": "Taraf eklendi."}) }
                    TALEP_HAZIRLA => json!("<template><content><![CDATA[1-ÖRNEK GIDA ' de Çalışan Özel durumuna göre MAAŞININ 1/4 üne haciz]]></content></template>"),
                    TALEP_GONDER => json!({"type": "success", "message": "Talebiniz gönderildi."}),
                    _ => Value::Null,
                }))
            }));
            let t = Tarama::new(Mod::Dosya, Kapsam::default());
            let mut uid = "U1".to_string();
            let r = rt.block_on(gonder(&t, &u, 1, &mut uid, "2024/9001", &borclu, &isv, taraf_ekle)).unwrap();
            let cagri = u.cagrilar.lock().unwrap().clone();
            (r, cagri)
        };
        let ornek = || Isveren { unvan: "ÖRNEK GIDA SANAYİ VE TİCARET LİMİTED ŞİRKETİ".into(), anahtar: isveren_anahtari("ÖRNEK GIDA SANAYİ VE TİCARET LİMİTED ŞİRKETİ"),
                                 vergi: "1234567890".into(), ..Default::default() };
        let adlar = |c: &[(String, Value)]| c.iter().map(|x| x.0.clone()).collect::<Vec<_>>();
        // 1) Aracı kurum zaten var: eklenmez, doğrudan gönderilir.
        let (r, c) = calis(true, true, ornek(), false);
        assert!(matches!(r.0, Sonuc::Gonderildi(_)) && !r.1 && r.3 == Some(440.0), "{r:?}");
        assert_eq!(adlar(&c), vec![BORCLU_LISTESI, TALEP_LISTESI, ARACI_LISTESI, TALEP_HAZIRLA, "IMZA", TALEP_GONDER]);
        let g = &c.iter().find(|x| x.0 == TALEP_GONDER).unwrap().1;
        assert_eq!((g["tutar"].as_str(), g["odemeTipi"].as_str(), g["kisiKurumId"].as_str(), g["talepGrupId"].as_str()), (Some("440"), Some("7"), Some("501"), Some("0")));
        let tb: Value = serde_json::from_str(g["talepBilgileri"].as_str().unwrap()).unwrap();
        assert_eq!((tb[0]["kurumId"].clone(), tb[0]["calismaDurumu"].clone()), (json!(900), json!(1)));
        // 2) Yok, onay yok: engel; kurum sorgusu / kayıt / gönderim YOK.
        let (r, c) = calis(false, true, ornek(), false);
        assert!(matches!(&r.0, Sonuc::Engel(m) if m.contains("aracı kişi / kurum olarak kayıtlı değil")), "{r:?}");
        assert!(!adlar(&c).iter().any(|x| x == KURUM_SORGULA || x == TARAF_KAYDET || x == TALEP_GONDER || x == "IMZA"), "{:?}", adlar(&c));
        // 3) Yok, onaylı, e-tebligat adresi var: e-tebligatla eklenir, MERSİS sorulmaz.
        let (r, c) = calis(false, true, ornek(), true);
        assert!(matches!(r.0, Sonuc::Gonderildi(_)) && r.1 && r.2 == "e_tebligat", "{r:?}");
        assert_eq!(adlar(&c), vec![BORCLU_LISTESI, TALEP_LISTESI, ARACI_LISTESI, KURUM_SORGULA, E_TEBLIGAT, TARAF_KAYDET, ARACI_LISTESI, TALEP_HAZIRLA, "IMZA", TALEP_GONDER]);
        let k = &c.iter().find(|x| x.0 == TARAF_KAYDET).unwrap().1;
        assert_eq!((k["uyapIslemTur"].as_str(), k["dosyaId"].as_str()), (Some("1"), Some("U1")));
        let tl: Value = serde_json::from_str(k["TarafList"].as_str().unwrap()).unwrap();
        assert_eq!((tl[0]["eTebligatAdresiKullan"].clone(), tl[0]["tarafSifati"]["rolID"].clone(), tl[0]["adresBilgisi"].clone()),
                   (json!(true), json!(71), json!("11111-22222-33333")));
        // 4) e-tebligat yok: tüzel kişide MERSİS adresi.
        let (r, c) = calis(false, false, ornek(), true);
        assert!(matches!(r.0, Sonuc::Gonderildi(_)) && r.2 == "mersis", "{r:?}");
        assert!(adlar(&c).iter().position(|x| x == E_TEBLIGAT) < adlar(&c).iter().position(|x| x == MERSIS_ADRESI), "önce e-tebligat");
        // 6) Gerçek kişi işveren, e-tebligat yok (1.12.2026, 2024/9001 düzeltmesi): kişi sorgusu portal gibi taraf sıfatıyla;
        //    kayıtta T.C. kimlik no (yanıtta olmasa da) ve mernisAdresiKullan = MERNİS sorgusunun yanıtı.
        let mut kisi = ornek();
        kisi.vergi.clear();
        kisi.tckn = "12345678901".into();
        let (r, c) = calis(false, false, kisi, true);
        assert!(matches!(r.0, Sonuc::Gonderildi(_)) && r.1 && r.2 == "mernis", "{r:?}");
        assert_eq!(adlar(&c), vec![BORCLU_LISTESI, TALEP_LISTESI, ARACI_LISTESI, KISI_SORGULA, E_TEBLIGAT, MERNIS_ADRESI, TARAF_KAYDET, ARACI_LISTESI, TALEP_HAZIRLA, "IMZA", TALEP_GONDER]);
        let ks = &c.iter().find(|x| x.0 == KISI_SORGULA).unwrap().1;
        assert_eq!((ks["tcKimlikNo"].clone(), ks["tarafSifati"].clone()), (json!("12345678901"), json!(71)));
        let k = &c.iter().find(|x| x.0 == TARAF_KAYDET).unwrap().1;
        let tl: Value = serde_json::from_str(k["TarafList"].as_str().unwrap()).unwrap();
        let t0 = &tl[0];
        assert_eq!((t0["tarafTuru"].clone(), t0["sorguTuru"].clone(), t0["temelBilgileri"]["tcKimlikNo"].clone(), t0["temelBilgileri"]["kisiKurumID"].clone()),
                   (json!("KISI"), json!(1), json!("12345678901"), json!("12345678901")));
        assert_eq!(t0["mernisAdresiKullan"]["adres"], json!("X MAH. 1 SK."), "MERNİS yanıtı olduğu gibi: {t0}");
        assert_eq!(t0["eTebligatAdresiKullan"], json!(false));
        // 5) Kimliksiz işveren: eklenmez (yanlış kurum riski).
        let mut kimliksiz = ornek();
        kimliksiz.vergi.clear();
        let (r, c) = calis(false, true, kimliksiz, true);
        assert!(matches!(&r.0, Sonuc::Engel(m) if m.contains("vergi numarası ya da T.C. kimlik numarası")), "{r:?}");
        assert!(!adlar(&c).iter().any(|x| x == TARAF_KAYDET || x == TALEP_GONDER));
    }

    #[test]
    fn gonderim_alanlari_odeme() {
        let a = gonderim_alanlari("u1", 9, 440.0, "[]", "x_imzali.udf", b"IMZALI".to_vec());
        let bul = |k: &str| a.iter().find(|x| x.0 == k).map(|x| String::from_utf8_lossy(&x.2).into_owned());
        assert_eq!((bul("tutar"), bul("talepGrupId"), bul("odemeTipi"), bul("smsSifre")), (Some("440".into()), Some("0".into()), Some("7".into()), Some("null".into())));
        assert!(bul("items").unwrap().contains("ICR_AVUKAT_PORTAL_HACIZ_TALEP"));
        let b = gonderim_alanlari("u1", 9, 0.0, "[]", "x.udf", vec![]);
        assert!(!b.iter().any(|x| x.0 == "odemeTipi"), "masrafsızda ödeme alanları yok");
        let i = istek_coz(&json!({"bag": 5, "isveren": "ornek gida", "taraf_ekle": true})).unwrap().unwrap();
        assert_eq!(i, MaasIstegi { bag: 5, isveren: "ornek gida".into(), taraf_ekle: true });
        assert!(istek_coz(&json!({"bag": 5})).is_err());
        assert_eq!(istek_coz(&Value::Null).unwrap(), None);
    }
}
