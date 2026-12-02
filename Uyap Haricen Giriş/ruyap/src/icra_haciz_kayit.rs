//! Haciz zincirinin veritabanı katmanı (şema 0033; plan: haciz talebi takibi, 2. aşama; 29.11.2026).
//!
//! Kayıtlı evrak listesi (`evrak`) ve tebligat kayıtlarından (`tebligat_barkod`) zincirleri hesaplar
//! ([`icra_haciz_zincir::zincir_kur`]) ve `haciz_zincir` tablosuna yazar. **UYAP'a gitmez**; yalnız zaten okunmuş veriyi
//! yorumlar. Hesap şuralardan çağrılır: toplu / tek dosya güncellemesinin sonu (`icra_guncelle::hesapla`) ve
//! `POST /__cu__/veri/haciz_zincir_hesapla` (elle; geçmişi doldurmak için).
//!
//! Kapsam: yalnız evrak listesi kayıtlı dosyalar. Tebligatı olup evrak listesi hiç okunmamış dosyada zincir kurulmaz:
//! cevap evrakı görülemeyeceği için her tebligat "cevap bekleniyor" görünürdü.
//!
//! Kamu çalışanı (maaşta tebligat beklenmez; kullanıcı, 29.11.2026): borçlunun en son SGK sorgusunda "kamu çalışanı"
//! alt sorgusu olumlu. Kişi düzeyindedir: sorgu başka dosyada yapılmış olsa da aynı kişinin borçlu olduğu her dosyada
//! geçerlidir.

use std::collections::{BTreeMap, HashMap, HashSet};

use chrono::{NaiveDate, NaiveDateTime};
use postgres::GenericClient;
use serde_json::{json, Value};

use crate::banka_cevabi::BankaCevabi;
use crate::icra_haciz_belge::{self as belge, AlacakHaczi, HacizYazisi, Mahrumiyet, Muzekkere, SerhYazisi, SgkHaczi, TalepIcerigi, TapuCevabi, TensipIcerigi};
use crate::icra_haciz_evrak::Evrak;
use crate::icra_haciz_zincir::{self as zincir, Belgeler, Esikler, TebligSonucu, Tebligat, Zincir};
use crate::icra_tebligat as teb;
use crate::icra_veri as veri;

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Hesap sonucu.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Sonuc {
    /// Evrak listesi kayıtlı, hesaplanan dosya sayısı.
    pub dosya: usize,
    /// Kurulan zincir (talep kalemi / talepsiz işlem) sayısı.
    pub zincir: usize,
    /// Eklenen ya da içeriği değişen satır.
    pub degisen: usize,
    /// Artık kurulmayan (silinen) satır.
    pub silinen: usize,
}

/// Zincirin kalıcı kimliği (dosya içinde tek).
pub fn anahtar(z: &Zincir) -> String {
    match z.kaynak {
        "portal" => format!("t{}:{}", z.talep_no.unwrap_or(0), z.kalem),
        "eski" => format!("e{}:{}", z.talep_no.unwrap_or(0), z.kalem),
        _ => {
            let ilk = z.yazilar.iter().map(|y| y.evrak_no).chain(z.tebligatlar.iter().map(|t| t.evrak_no)).chain(z.cevaplar.iter().map(|c| c.evrak_no)).min();
            format!("s{}:{}", ilk.unwrap_or(0), z.kalem)
        }
    }
}

fn sonuc_kodu(s: TebligSonucu) -> (&'static str, Option<NaiveDate>) {
    match s {
        TebligSonucu::Yolda => ("yolda", None),
        TebligSonucu::Edildi(g) => ("edildi", g),
        TebligSonucu::Iade(g) => ("iade", g),
    }
}

/// Ayrıntı (yazılar, muhatap başına tebligat ve cevabı, bağlanamayan cevaplar): dosya kartında gösterilir.
pub fn ayrinti(z: &Zincir) -> Value {
    let zaman = |t: Option<NaiveDateTime>| t.map(|x| x.format("%Y-%m-%dT%H:%M:%S").to_string());
    let gun = |g: Option<NaiveDate>| g.map(|x| x.format("%Y-%m-%d").to_string());
    json!({
        "yazilar": z.yazilar.iter().map(|y| json!({"no": y.evrak_no, "tarih": zaman(y.tarih), "tur": y.tur, "adim": y.adim, "aday": y.aday})).collect::<Vec<_>>(),
        "tebligatlar": z.tebligatlar.iter().map(|t| {
            let (kod, sg) = sonuc_kodu(t.sonuc);
            json!({"no": t.evrak_no, "gun": gun(t.gun), "muhatap": t.muhatap, "barkod": t.barkod, "sonuc": kod, "sonuc_gunu": gun(sg),
                   "cevap_no": t.cevap_no, "cevap_tarihi": zaman(t.cevap_tarihi), "cevap_sonucu": t.cevap_sonucu, "cevap_tutari": t.cevap_tutari})
        }).collect::<Vec<_>>(),
        "cevaplar": z.cevaplar.iter().map(|c| json!({"no": c.evrak_no, "tarih": zaman(c.tarih), "sonuc": c.sonuc})).collect::<Vec<_>>(),
        "gerekce": z.gerekce, "konular": z.konular, "muhatap_beklenen": z.muhatap_beklenen, "islem_sonucu": z.islem_sonucu,
        "haciz_gunu": gun(z.haciz_gunu),
    })
}

/// Evrak listesi satırları: dosya → (satırlar, ek adı kaydedilmemiş tensiplerin numaraları).
fn evraklari_oku<C: GenericClient>(c: &mut C, dosya: &Option<Vec<i64>>) -> Result<BTreeMap<i64, (Vec<Evrak>, HashSet<i32>)>, String> {
    let mut out: BTreeMap<i64, (Vec<Evrak>, HashSet<i32>)> = BTreeMap::new();
    let satirlar = c
        .query(
            "SELECT dosya_id, birim_evrak_no, coalesce(evrak_turu, ''), coalesce(aciklama, ''), evrak_tarihi::timestamp, ekler, alanlar_zamani IS NULL
               FROM evrak WHERE ($1::bigint[] IS NULL OR dosya_id = ANY($1)) AND birim_evrak_no IS NOT NULL",
            &[dosya],
        )
        .map_err(hata)?;
    for s in satirlar {
        let (d, no, tur, aciklama, tarih, ekler, alansiz): (i64, i32, String, String, Option<NaiveDateTime>, Option<Value>, bool) =
            (s.get(0), s.get(1), s.get(2), s.get(3), s.get(4), s.get(5), s.get(6));
        let ekler: Vec<String> = ekler
            .as_ref()
            .and_then(Value::as_array)
            .map(|a| a.iter().filter_map(|k| k.get("ad").and_then(Value::as_str)).map(str::to_string).collect())
            .unwrap_or_default();
        let girdi = out.entry(d).or_default();
        if alansiz && teb::tur_anahtar(&tur) == "tensip zapti" {
            girdi.1.insert(no);
        }
        girdi.0.push(Evrak { no, tarih, tur, aciklama, ekler });
    }
    Ok(out)
}

/// Banka ve maaş tebligatları: dosya → kayıtlar.
fn tebligatlari_oku<C: GenericClient>(c: &mut C, dosya: &Option<Vec<i64>>) -> Result<HashMap<i64, Vec<Tebligat>>, String> {
    let mut out: HashMap<i64, Vec<Tebligat>> = HashMap::new();
    let satirlar = c
        .query(
            "SELECT dosya_id, coalesce(birim_evrak_no, 0), evrak_gunu, coalesce(tebligat_turu, ''), coalesce(muhatap_adi, ''), coalesce(barkod, ''),
                    coalesce(elektronik_tebligat, false), coalesce(ptt_durumu, ''), son_islem_zamani::date, coalesce(son_islem_tarihi, ''),
                    coalesce(evrak_aciklama, ''), coalesce(evrak_tarihi, '')
               FROM tebligat_barkod WHERE ($1::bigint[] IS NULL OR dosya_id = ANY($1))",
            &[dosya],
        )
        .map_err(hata)?;
    for s in satirlar {
        let tur: String = s.get(3);
        let grup = teb::tebligat_grubu(&tur);
        if grup != "Banka" && grup != "Maaş" {
            continue;
        }
        let (d, no, gun, muhatap, barkod, e_teb, ptt, son_gun, son_metin, aciklama, evrak_tarihi): (i64, i32, Option<NaiveDate>, String, String, bool, String, Option<NaiveDate>, String, String, String) =
            (s.get(0), s.get(1), s.get(2), s.get(4), s.get(5), s.get(6), s.get(7), s.get(8), s.get(9), s.get(10), s.get(11));
        let gun = gun.or_else(|| teb::teblig_tarihini_coz(&evrak_tarihi));
        let son = son_gun.or_else(|| teb::teblig_tarihini_coz(&son_metin));
        out.entry(d).or_default().push(Tebligat { evrak_no: no, gun, grup: grup.to_string(), muhatap, barkod, sonuc: zincir::teblig_sonucu(e_teb, &ptt, son, &aciklama) });
    }
    Ok(out)
}

/// Okunmuş belge içerikleri: dosya → evrak numarasına göre talep / tensip / yazı.
fn belgeleri_oku<C: GenericClient>(c: &mut C, dosya: &Option<Vec<i64>>) -> Result<HashMap<i64, Belgeler>, String> {
    let mut out: HashMap<i64, Belgeler> = HashMap::new();
    for s in c.query("SELECT dosya_id, birim_evrak_no, tur, icerik FROM haciz_belge WHERE ($1::bigint[] IS NULL OR dosya_id = ANY($1))", &[dosya]).map_err(hata)? {
        let (d, no, tur, icerik): (i64, i32, String, Value) = (s.get(0), s.get(1), s.get(2), s.get(3));
        let b = out.entry(d).or_default();
        match tur.as_str() {
            "talep" => {
                b.talepler.insert(no, TalepIcerigi::jsondan(&icerik));
            }
            "tensip" => {
                b.tensipler.insert(no, TensipIcerigi::jsondan(&icerik));
            }
            "yazi" => {
                b.yazilar.insert(no, HacizYazisi::jsondan(&icerik));
            }
            "mahrumiyet" => {
                b.mahrumiyetler.insert(no, Mahrumiyet::jsondan(&icerik));
            }
            "tapu_cevap" => {
                b.tapu_cevaplari.insert(no, TapuCevabi::jsondan(&icerik));
            }
            "serh_yazisi" => {
                b.serh_yazilari.insert(no, SerhYazisi::jsondan(&icerik));
            }
            "muzekkere" => {
                b.muzekkereler.insert(no, Muzekkere::jsondan(&icerik));
            }
            "alacak" => {
                b.alacak_hacizleri.insert(no, AlacakHaczi::jsondan(&icerik));
            }
            "sgk" => {
                b.sgk_hacizleri.insert(no, SgkHaczi::jsondan(&icerik));
            }
            "banka_cevap" => {
                b.banka_cevaplari.insert(no, BankaCevabi::jsondan(&icerik));
            }
            // "okunamadi": belge indirildi ama çözülemedi; zincire girmez (yalnız yeniden indirilmesin diye durur).
            _ => {}
        }
    }
    Ok(out)
}

/// Okuyucuların sürümü. Çözülemeyen belge "okunamadi" diye bu sürümle işaretlenir ve yeniden İNDİRİLMEZ; okuyucular
/// geliştirilip sayı artırılınca o belgeler bir kez daha denenir ([`okunmus_evraklar`]).
pub const OKUYUCU_SURUMU: i64 = 1;

/// Belgesi okunan evrak türleri (anahtar: `tur_anahtar`) → kayıt türü. Okuyucusu olmayan tür `None`.
pub fn belge_turu(evrak_turu: &str) -> Option<&'static str> {
    Some(match teb::tur_anahtar(evrak_turu).as_str() {
        "avukat portal haciz talebi" => "talep",
        "tensip zapti" => "tensip",
        "icra daireleri haciz teblig yazisi" | "icra daireleri banka haciz yazisi" => "yazi",
        "tasit mahrumiyet ekleme/kaldirma evraki" => "mahrumiyet",
        "tasinmaz serh ekleme cevap evraki" => "tapu_cevap",
        "tasinmaz serh ekleme yazisi" => "serh_yazisi",
        "haciz karar yazisi" | "icra dairesi genel yazi" => "muzekkere",
        "dosya alacagina haciz ekleme evraki" => "alacak",
        "sgk haciz ekleme raporu" => "sgk",
        "89/1 haciz ihbarnamesi cevabi" | "bankadan gelen cevap yazisi" => "banka_cevap",
        _ => return None,
    })
}

/// PDF mi (imza ilk 1 KB içinde: başında önek / BOM olan PDF de kabul edilir).
fn pdf_mi(bayt: &[u8]) -> bool {
    bayt[..bayt.len().min(1024)].windows(4).any(|w| w == b"%PDF")
}

/// Belgeyi türüne göre çözer: içerik (json) ya da çözülemediyse `None`.
fn belge_coz(tur: &'static str, bayt: &[u8]) -> Option<Value> {
    match tur {
        "mahrumiyet" => {
            if !pdf_mi(bayt) {
                return None;
            }
            // UYAP'ın kendi küçük PDF'i: kaba okuyucu yeter (gerçek örneklerde iki okuyucu aynı sonucu verdi).
            let m = belge::mahrumiyet_coz(&teb::pdf_govde_metni(bayt));
            // Ne ekleme ne kaldırma okunabildiyse içerik yoktur.
            (m.islem != "belirsiz").then(|| m.json())
        }
        "tapu_cevap" => {
            if !pdf_mi(bayt) {
                return None;
            }
            // Satırlı metin gerekir (taşınmaz tablosu satır satır okunur); sonuç, yevmiye ve gün iki okuyucuda aynıdır.
            let t = belge::tapu_cevabi_coz(&crate::pdf_metin::metin_ya_da_kaba(bayt));
            // Sonuç anlaşılamadıysa içerik yoktur ("okunamadi": okuyucu geliştirilince yeniden denenir).
            t.yapildi.is_some().then(|| t.json())
        }
        "alacak" | "sgk" => {
            if !pdf_mi(bayt) {
                return None;
            }
            // SGK raporunda Türkçe harfler yazı tipi tablosundadır: yazı tipini çözen okuyucu gerekir.
            let metin = crate::pdf_metin::metin_ya_da_kaba(bayt);
            if tur == "alacak" {
                let a = belge::alacak_haczi_coz(&metin);
                (a.islem != "belirsiz").then(|| a.json())
            } else {
                let s = belge::sgk_haczi_coz(&metin);
                (s.islem != "belirsiz").then(|| s.json())
            }
        }
        "banka_cevap" => {
            // Banka cevabı: PDF ya da içinde PDF olan paket (.eyp). Metin çıkmıyorsa (taranmış belge, e-posta kabuğu)
            // sonuç uydurulmaz.
            let metin = crate::pdf_metin::belge_metni(bayt);
            if metin.chars().filter(|c| c.is_alphabetic()).count() < 40 {
                return None;
            }
            let c = crate::banka_cevabi::coz(&metin);
            let mut v = c.json();
            // Sonucu anlaşılamayan cevabın METNİ saklanır: kalıplar geliştirilince UYAP'a gitmeden yeniden yorumlanır
            // (yoksa tek yol belgeyi yeniden indirmek olurdu).
            if c.sonuc == "belirsiz" {
                v["metin"] = json!(metin.chars().take(20_000).collect::<String>());
            }
            Some(v)
        }
        _ => {
            let u = crate::udf_oku::oku_her_bicim(bayt)?;
            match tur {
                "talep" => u.alan("talepAciklama").map(|t| belge::talep_coz(t).json()),
                "tensip" => Some(belge::tensip_coz(u.alan("kararAciklama").unwrap_or(&u.metin)).json()),
                "yazi" => Some(belge::haciz_yazisi_coz(&u).json()),
                "serh_yazisi" => {
                    let s = belge::serh_yazisi_coz(&u);
                    (!s.parseller.is_empty()).then(|| s.json())
                }
                // Müzekkere her zaman kaydedilir: konusu "diger" çıkan genel yazı da bilgidir (aday değildir).
                "muzekkere" => Some(belge::muzekkere_coz(&u).json()),
                _ => None,
            }
        }
    }
}

/// İndirilmiş bir belgeyi okuyup içeriğini kaydeder (belgenin kendisi saklanmaz). Evrak türüne göre ([`belge_turu`]):
/// portal haciz talebi, tensip zaptı, haciz tebliğ yazısı / banka haciz yazısı, şerh yazısı, haciz karar yazısı / genel
/// yazı (UDF); taşıt mahrumiyet evrakı, tapu şerh cevabı, alacak haczi evrakı, SGK haciz raporu (UYAP'ın kendi PDF'i);
/// banka cevabı (PDF ya da paket). Döner: kaydedilen içeriğin türü; belge bu türlerden değilse `None` (kayıt yapılmaz);
/// türü tanınıp içeriği çözülemeyen belge `"okunamadi"` diye işaretlenir (yeniden indirilmesin). Zincirin yenilenmesi
/// için ardından [`zincirleri_guncelle`].
pub fn belge_oku_kaydet<C: GenericClient>(c: &mut C, dosya: i64, evrak_no: i32, evrak_turu: &str, bayt: &[u8]) -> Result<Option<&'static str>, String> {
    let Some(beklenen) = belge_turu(evrak_turu) else { return Ok(None) };
    belge_kaydet(c, dosya, evrak_no, beklenen, bayt).map(Some)
}

/// [`belge_oku_kaydet`]in tür kodu bilinen hâli (`beklenen`: [`belge_turu`] kodu). Döner: kaydedilen tür ya da `"okunamadi"`.
pub fn belge_kaydet<C: GenericClient>(c: &mut C, dosya: i64, evrak_no: i32, beklenen: &'static str, bayt: &[u8]) -> Result<&'static str, String> {
    // Okuyucu bozuk belgede çökerse (beklenmez; sınırları var) iş durmasın: belge "okunamadi" sayılır.
    let cozulen = std::panic::catch_unwind(|| belge_coz(beklenen, bayt)).unwrap_or(None);
    let (tur, icerik): (&'static str, Value) = match cozulen {
        // Her kayıtta okuyucu sürümü durur (ileride seçerek yeniden yorumlamak için).
        Some(mut icerik) => {
            if let Some(o) = icerik.as_object_mut() {
                o.insert("surum".into(), json!(OKUYUCU_SURUMU));
            }
            (beklenen, icerik)
        }
        None => ("okunamadi", json!({"beklenen": beklenen, "surum": OKUYUCU_SURUMU, "boyut": bayt.len()})),
    };
    c.execute(
        "INSERT INTO haciz_belge (dosya_id, birim_evrak_no, tur, icerik) VALUES ($1, $2, $3, $4)
         ON CONFLICT (dosya_id, birim_evrak_no) DO UPDATE SET tur = EXCLUDED.tur, icerik = EXCLUDED.icerik, okunma = now()",
        &[&dosya, &evrak_no, &tur, &icerik],
    )
    .map_err(hata)?;
    Ok(tur)
}

/// UYAP'ın vermediği belge bu kadar denemeden sonra [`VAZGECME_GUN`] gün boyunca yeniden istenmez.
pub const DENEME_SINIRI: i64 = 2;
/// Vazgeçilen belgenin yeniden denenmesi için geçmesi gereken gün (UYAP'taki geçici sorun düzelmiş olabilir).
pub const VAZGECME_GUN: i32 = 30;

/// UYAP'ın vermediği belge (HTTP hatası, boş yanıt, belge yerine başka içerik): deneme sayısı artırılır. Böylece kalıcı
/// olarak alınamayan belge her çalıştırmada yeniden İSTENMEZ ([`okunmus_toplu`]). Okunmuş belgenin kaydına dokunulmaz.
/// Döner: deneme sayısı.
pub fn belge_alinamadi_kaydet<C: GenericClient>(c: &mut C, dosya: i64, evrak_no: i32, beklenen: &str, neden: &str) -> Result<i64, String> {
    let s = c
        .query_opt(
            "INSERT INTO haciz_belge (dosya_id, birim_evrak_no, tur, icerik)
             VALUES ($1, $2, 'alinamadi', jsonb_build_object('beklenen', $3::text, 'neden', $4::text, 'deneme', 1))
             ON CONFLICT (dosya_id, birim_evrak_no) DO UPDATE SET
                 icerik = jsonb_build_object('beklenen', $3::text, 'neden', $4::text, 'deneme',
                     CASE WHEN haciz_belge.tur = 'alinamadi' AND haciz_belge.okunma > now() - make_interval(days => $5)
                          THEN coalesce((haciz_belge.icerik->>'deneme')::bigint, 0) + 1 ELSE 1 END),
                 tur = 'alinamadi', okunma = now()
               WHERE haciz_belge.tur IN ('alinamadi', 'okunamadi')
             RETURNING (icerik->>'deneme')::bigint",
            &[&dosya, &evrak_no, &beklenen, &veri::kirp(neden, 200), &VAZGECME_GUN],
        )
        .map_err(hata)?;
    Ok(s.map_or(0, |s| s.get(0)))
}

/// Daha önce [`DENEME_SINIRI`] kez alınamadığı için şimdilik istenmeyen belge sayısı (rapor için).
pub fn vazgecilen_sayisi<C: GenericClient>(c: &mut C, dosya: i64) -> Result<i64, String> {
    Ok(c.query_one(
        "SELECT count(*) FROM haciz_belge
          WHERE dosya_id = $1 AND tur = 'alinamadi' AND coalesce((icerik->>'deneme')::bigint, 0) >= $2 AND okunma > now() - make_interval(days => $3)",
        &[&dosya, &DENEME_SINIRI, &VAZGECME_GUN],
    )
    .map_err(hata)?
    .get(0))
}

/// Belgesi zaten okunmuş (ya da bu okuyucu sürümüyle denenip çözülememiş; ya da iki kez alınamamış) evrak numaraları:
/// yeniden indirilmezler.
pub fn okunmus_evraklar<C: GenericClient>(c: &mut C, dosya: i64) -> Result<HashSet<i32>, String> {
    Ok(okunmus_toplu(c, &[dosya])?.remove(&dosya).unwrap_or_default())
}

/// [`okunmus_evraklar`]ın çok dosyalı hâli: dosya → okunmuş evrak numaraları.
pub fn okunmus_toplu<C: GenericClient>(c: &mut C, dosyalar: &[i64]) -> Result<HashMap<i64, HashSet<i32>>, String> {
    let mut out: HashMap<i64, HashSet<i32>> = HashMap::new();
    for s in c
        .query(
            "SELECT dosya_id, birim_evrak_no FROM haciz_belge
              WHERE dosya_id = ANY($1)
                AND CASE tur WHEN 'okunamadi' THEN coalesce((icerik->>'surum')::bigint, 0) >= $2
                             WHEN 'alinamadi' THEN coalesce((icerik->>'deneme')::bigint, 0) >= $3 AND okunma > now() - make_interval(days => $4)
                             ELSE true END",
            &[&dosyalar, &OKUYUCU_SURUMU, &DENEME_SINIRI, &VAZGECME_GUN],
        )
        .map_err(hata)?
    {
        out.entry(s.get(0)).or_default().insert(s.get(1));
    }
    Ok(out)
}

/// Borçlusu kamu çalışanı olan dosyalar (en son SGK sorgusundaki "kamu çalışanı" alt sorgusu olumlu; kişi düzeyinde).
fn kamu_dosyalari<C: GenericClient>(c: &mut C, dosya: &Option<Vec<i64>>) -> Result<HashSet<i64>, String> {
    Ok(c.query(
        "WITH son AS (
             SELECT DISTINCT ON (dt.taraf_id) dt.taraf_id, a.durum
               FROM borclu_sorgu s
               JOIN dosya_taraf dt ON dt.id = s.borclu_id
               JOIN sorgu_sgk_alt a ON a.sorgu_id = s.id AND a.alt_tur = 'kamu_calisan'
              ORDER BY dt.taraf_id, s.sorgulama_zamani DESC NULLS LAST, s.id DESC)
         SELECT DISTINCT dt.dosya_id FROM son JOIN dosya_taraf dt ON dt.taraf_id = son.taraf_id AND dt.rol = 'borclu'
          WHERE son.durum = 'var' AND ($1::bigint[] IS NULL OR dt.dosya_id = ANY($1))",
        &[dosya],
    )
    .map_err(hata)?
    .iter()
    .map(|s| s.get(0))
    .collect())
}

const YAZ: &str = "INSERT INTO haciz_zincir (dosya_id, anahtar, kaynak, kalem, talep_evrak_no, talep_tarihi, tensip_evrak_no, karar, karar_tarihi,
                                         yazi_evrak_no, yazi_tarihi, yazi_sayisi, yazi_aday, tebligat_sayisi, teblig_sayisi, iade_sayisi, cevap_sayisi,
                                         kep, durum, bekleme, bekleme_baslangic, bekleme_son_gun, bekleme_kesin, ilk_gun, ayrinti, parmak_izi)
     VALUES ($1, $2, $3, $4, $5, $6::timestamp, $7, $8, $9::timestamp, $10, $11::timestamp, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26)
     ON CONFLICT (dosya_id, anahtar) DO UPDATE SET
         kaynak = EXCLUDED.kaynak, kalem = EXCLUDED.kalem, talep_evrak_no = EXCLUDED.talep_evrak_no, talep_tarihi = EXCLUDED.talep_tarihi,
         tensip_evrak_no = EXCLUDED.tensip_evrak_no, karar = EXCLUDED.karar, karar_tarihi = EXCLUDED.karar_tarihi,
         yazi_evrak_no = EXCLUDED.yazi_evrak_no, yazi_tarihi = EXCLUDED.yazi_tarihi, yazi_sayisi = EXCLUDED.yazi_sayisi, yazi_aday = EXCLUDED.yazi_aday,
         tebligat_sayisi = EXCLUDED.tebligat_sayisi, teblig_sayisi = EXCLUDED.teblig_sayisi, iade_sayisi = EXCLUDED.iade_sayisi,
         cevap_sayisi = EXCLUDED.cevap_sayisi, kep = EXCLUDED.kep, durum = EXCLUDED.durum, bekleme = EXCLUDED.bekleme,
         bekleme_baslangic = EXCLUDED.bekleme_baslangic, bekleme_son_gun = EXCLUDED.bekleme_son_gun, bekleme_kesin = EXCLUDED.bekleme_kesin,
         ilk_gun = EXCLUDED.ilk_gun, ayrinti = EXCLUDED.ayrinti, parmak_izi = EXCLUDED.parmak_izi, guncelleme = now()";

/// Zincirin tabloya yazılan hâli.
struct Satir<'a> {
    z: &'a Zincir,
    anahtar: String,
    yazi_no: Option<i32>,
    yazi_tarihi: Option<NaiveDateTime>,
    yazi_sayisi: i32,
    yazi_aday: bool,
    tebligat: i32,
    teblig: i32,
    iade: i32,
    cevap: i32,
    ayrinti: Value,
}

impl<'a> Satir<'a> {
    fn kur(z: &'a Zincir) -> Self {
        let ilk_yazi = z.islemler().min_by_key(|y| (y.tarih, y.evrak_no));
        let yazi_sayisi = z.islemler().count() as i32;
        Satir {
            z,
            anahtar: anahtar(z),
            yazi_no: ilk_yazi.map(|y| y.evrak_no),
            yazi_tarihi: ilk_yazi.and_then(|y| y.tarih),
            yazi_sayisi,
            yazi_aday: yazi_sayisi > 0 && z.islemler().all(|y| y.aday),
            tebligat: z.tebligatlar.len() as i32,
            // Cevabı gelen tebligat tebliğ edilmiş sayılır (PTT durumu eski kalmış olabilir).
            teblig: z.tebligatlar.iter().filter(|t| t.cevap_no.is_some() || matches!(t.sonuc, TebligSonucu::Edildi(_))).count() as i32,
            iade: z.tebligatlar.iter().filter(|t| matches!(t.sonuc, TebligSonucu::Iade(_))).count() as i32,
            cevap: (z.cevapli() + z.cevaplar.len()) as i32,
            ayrinti: ayrinti(z),
        }
    }

    /// Satır içeriğinin özeti: kayıttakiyle aynıysa satıra dokunulmaz.
    fn parmak_izi(&self) -> String {
        use md5::{Digest as _, Md5};
        let z = self.z;
        let b = z.bekleme.as_ref();
        let icerik = json!([
            z.kaynak, z.kalem, z.talep_no, z.talep_tarihi.map(|t| t.to_string()), z.tensip_no, z.karar, z.karar_tarihi.map(|t| t.to_string()),
            self.yazi_no, self.yazi_tarihi.map(|t| t.to_string()), self.yazi_sayisi, self.yazi_aday, self.tebligat, self.teblig, self.iade, self.cevap,
            z.kep, z.durum.kod(), b.map(|x| x.ne), b.map(|x| x.baslangic.to_string()), b.map(|x| x.son_gun.to_string()), b.map_or(true, |x| x.kesin),
            z.ilk_gun().map(|g| g.to_string()), self.ayrinti,
        ]);
        hex::encode(Md5::digest(icerik.to_string().as_bytes()))
    }
}

/// [`zincirleri_kur`] sonucu: dosyanın kayıtlı evrak listesi, ek adı kaydedilmemiş tensipleri (eski biçimli kayıt) ve
/// o listeden kurulan zincirler.
pub(crate) struct Kurulan {
    pub evraklar: Vec<Evrak>,
    pub ek_bilinmeyen: HashSet<i32>,
    /// İçeriği okunmuş ve kalem cümlesi çıkmış tensipler (şablonlu tensip): kalemler buradan bilindiği için talebin
    /// ayrıca indirilmesi gerekmez.
    pub kalemli_tensipler: HashSet<i32>,
    pub zincirler: Vec<Zincir>,
}

/// Zincirleri KAYDA YAZMADAN kurar (belge indirme kararları ve tahmini için; `icra_haciz_indir`). Yalnız evrak listesi
/// kayıtlı dosyalar döner. `dosyalar` verilmezse bütün dosyalar.
pub(crate) fn zincirleri_kur<C: GenericClient>(c: &mut C, dosyalar: Option<Vec<i64>>, bugun: NaiveDate) -> Result<BTreeMap<i64, Kurulan>, String> {
    let tatiller = veri::resmi_tatiller(c)?;
    let evraklar = evraklari_oku(c, &dosyalar)?;
    let tebligatlar = tebligatlari_oku(c, &dosyalar)?;
    let kamu = kamu_dosyalari(c, &dosyalar)?;
    let belgeler = belgeleri_oku(c, &dosyalar)?;
    let (belgesiz, bos, esik) = (Belgeler::default(), Vec::new(), Esikler::default());
    Ok(evraklar
        .into_iter()
        .map(|(d, (evraklar, ek_bilinmeyen))| {
            let b = belgeler.get(&d).unwrap_or(&belgesiz);
            let zincirler = zincir::zincir_kur(&evraklar, tebligatlar.get(&d).unwrap_or(&bos), &ek_bilinmeyen, b, kamu.contains(&d), bugun, &tatiller, &esik);
            let kalemli_tensipler = b.tensipler.iter().filter(|(_, t)| !t.kararlar.is_empty()).map(|(no, _)| *no).collect();
            (d, Kurulan { evraklar, ek_bilinmeyen, kalemli_tensipler, zincirler })
        })
        .collect())
}

/// Zincirleri yeniden hesaplar ve yazar. `dosya` verilirse yalnız o dosya; verilmezse evrak listesi kayıtlı bütün
/// dosyalar. Değişmeyen satıra dokunulmaz (parmak izi aynıysa veritabanına gidilmez; `guncelleme` korunur); artık
/// kurulmayan satır silinir (evrak listesi silinmiş dosyanınkiler dahil).
pub fn zincirleri_guncelle<C: GenericClient>(c: &mut C, dosya: Option<i64>, bugun: NaiveDate) -> Result<Sonuc, String> {
    let mut tx = c.transaction().map_err(hata)?;
    let secim = dosya.map(|d| vec![d]);
    let tatiller = veri::resmi_tatiller(&mut tx)?;
    let evraklar = evraklari_oku(&mut tx, &secim)?;
    let tebligatlar = tebligatlari_oku(&mut tx, &secim)?;
    let kamu = kamu_dosyalari(&mut tx, &secim)?;
    let belgeler = belgeleri_oku(&mut tx, &secim)?;
    let belgesiz = Belgeler::default();
    let mevcut: HashMap<(i64, String), (i64, String)> = tx
        .query("SELECT dosya_id, anahtar, id, parmak_izi FROM haciz_zincir WHERE ($1::bigint IS NULL OR dosya_id = $1)", &[&dosya])
        .map_err(hata)?
        .iter()
        .map(|s| ((s.get(0), s.get(1)), (s.get(2), s.get(3))))
        .collect();
    let esik = Esikler::default();
    let yaz = tx.prepare(YAZ).map_err(hata)?;
    let mut sonuc = Sonuc::default();
    let mut kalan: HashSet<i64> = HashSet::new();
    let bos: Vec<Tebligat> = Vec::new();
    for (d, (ev, ek_bilinmeyen)) in &evraklar {
        sonuc.dosya += 1;
        let zincirler =
            zincir::zincir_kur(ev, tebligatlar.get(d).unwrap_or(&bos), ek_bilinmeyen, belgeler.get(d).unwrap_or(&belgesiz), kamu.contains(d), bugun, &tatiller, &esik);
        sonuc.zincir += zincirler.len();
        for z in &zincirler {
            let s = Satir::kur(z);
            let iz = s.parmak_izi();
            let eski = mevcut.get(&(*d, s.anahtar.clone()));
            if let Some((id, _)) = eski {
                kalan.insert(*id);
            }
            if eski.is_some_and(|(_, e)| *e == iz) {
                continue;
            }
            let b = z.bekleme.as_ref();
            tx.execute(
                &yaz,
                &[
                    d, &s.anahtar, &z.kaynak, &z.kalem, &z.talep_no, &z.talep_tarihi, &z.tensip_no, &z.karar, &z.karar_tarihi,
                    &s.yazi_no, &s.yazi_tarihi, &s.yazi_sayisi, &s.yazi_aday, &s.tebligat, &s.teblig, &s.iade, &s.cevap,
                    &z.kep, &z.durum.kod(), &b.map(|x| x.ne), &b.map(|x| x.baslangic), &b.map(|x| x.son_gun), &b.map_or(true, |x| x.kesin),
                    &z.ilk_gun(), &s.ayrinti, &iz,
                ],
            )
            .map_err(hata)?;
            sonuc.degisen += 1;
        }
    }
    let silinecek: Vec<i64> = mevcut.values().map(|(id, _)| *id).filter(|id| !kalan.contains(id)).collect();
    if !silinecek.is_empty() {
        sonuc.silinen = tx.execute("DELETE FROM haciz_zincir WHERE id = ANY($1)", &[&silinecek]).map_err(hata)? as usize;
    }
    tx.commit().map_err(hata)?;
    Ok(sonuc)
}

/// Bir dosyanın zincirleri (dosya kartı için): satır + ayrıntı; `gecikti` bugüne göre hesaplanır.
pub fn dosya_zincirleri<C: GenericClient>(c: &mut C, dosya: i64, bugun: NaiveDate) -> Result<Value, String> {
    let satirlar = c
        .query(
            "SELECT id, anahtar, kaynak, kalem, talep_evrak_no, to_char(talep_tarihi, 'YYYY-MM-DD\"T\"HH24:MI'), tensip_evrak_no, karar,
                    to_char(karar_tarihi, 'YYYY-MM-DD\"T\"HH24:MI'), yazi_evrak_no, to_char(yazi_tarihi, 'YYYY-MM-DD\"T\"HH24:MI'), yazi_sayisi, yazi_aday,
                    tebligat_sayisi, teblig_sayisi, iade_sayisi, cevap_sayisi, kep, durum, bekleme, bekleme_baslangic, bekleme_son_gun, bekleme_kesin, ayrinti
               FROM haciz_zincir WHERE dosya_id = $1 ORDER BY ilk_gun NULLS LAST, talep_evrak_no NULLS LAST, kalem",
            &[&dosya],
        )
        .map_err(hata)?;
    let gun = |g: Option<NaiveDate>| g.map(|x| x.format("%Y-%m-%d").to_string());
    Ok(Value::Array(
        satirlar
            .iter()
            .map(|s| {
                let (son, kesin): (Option<NaiveDate>, bool) = (s.get(21), s.get(22));
                json!({
                    "id": s.get::<_, i64>(0), "anahtar": s.get::<_, String>(1), "kaynak": s.get::<_, String>(2), "kalem": s.get::<_, String>(3),
                    "talep_no": s.get::<_, Option<i32>>(4), "talep_tarihi": s.get::<_, Option<String>>(5), "tensip_no": s.get::<_, Option<i32>>(6),
                    "karar": s.get::<_, Option<String>>(7), "karar_tarihi": s.get::<_, Option<String>>(8), "yazi_no": s.get::<_, Option<i32>>(9),
                    "yazi_tarihi": s.get::<_, Option<String>>(10), "yazi_sayisi": s.get::<_, i32>(11), "yazi_aday": s.get::<_, bool>(12),
                    "tebligat": s.get::<_, i32>(13), "teblig": s.get::<_, i32>(14), "iade": s.get::<_, i32>(15), "cevap": s.get::<_, i32>(16),
                    "kep": s.get::<_, bool>(17), "durum": s.get::<_, String>(18), "bekleme": s.get::<_, Option<String>>(19),
                    "bekleme_baslangic": gun(s.get(20)), "bekleme_son_gun": gun(son), "gecikti": kesin && son.is_some_and(|g| bugun > g),
                    "ayrinti": s.get::<_, Value>(23),
                })
            })
            .collect(),
    ))
}

/// Bir bakışta sayım: duruma ve kaleme göre zincir sayısı, süresi geçen bekleyişler.
pub fn ozet<C: GenericClient>(c: &mut C, bugun: NaiveDate) -> Result<Value, String> {
    let satirlar = c
        .query(
            "SELECT durum, kalem, count(*), count(*) FILTER (WHERE bekleme IS NOT NULL AND bekleme_kesin AND bekleme_son_gun < $1)
               FROM haciz_zincir GROUP BY durum, kalem ORDER BY durum, kalem",
            &[&bugun],
        )
        .map_err(hata)?;
    let (mut toplam, mut geciken) = (0i64, 0i64);
    let kirilim: Vec<Value> = satirlar
        .iter()
        .map(|s| {
            let (n, g): (i64, i64) = (s.get(2), s.get(3));
            toplam += n;
            geciken += g;
            json!({"durum": s.get::<_, String>(0), "kalem": s.get::<_, String>(1), "adet": n, "geciken": g})
        })
        .collect();
    let dosya: i64 = c.query_one("SELECT count(DISTINCT dosya_id) FROM haciz_zincir", &[]).map_err(hata)?.get(0);
    Ok(json!({"dosya": dosya, "zincir": toplam, "geciken": geciken, "kirilim": kirilim}))
}

#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use crate::icra_kayit as kayit;
    use crate::icra_veri::{dosya_kunyesi_kaydet, YargiTuru};
    let g = |y, a, d| NaiveDate::from_ymd_opt(y, a, d).unwrap();
    let sessiz = |_: &str| {};
    let rec = |no: &str, id: &str| {
        json!({"dosyaId": id, "dosyaNo": no, "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
               "birimAdi": "Haciz Zinciri Denemesi İcra Dairesi", "birimId": 98451, "dosyaAcilisTarihi": "01.03.2026"})
    };
    let (d, _) = dosya_kunyesi_kaydet(c, &rec("2026/961", "hz-1"), Some(YargiTuru::Icra.kod())).unwrap();
    kayit::dosya_taraf_kaydet(c, d, &[json!({"adi": "ZİNCİR DENEME", "rol": "Borçlu", "kisiKurum": "Kişi"})], &sessiz).unwrap();
    const EK: &str = "Kararla İlişkili Tensip - Genel Haciz Talebi-";
    let ek = |ad: String| json!([{"evrakId": "hz-ek", "sira": 1, "ekTuru": ad}]);
    // Banka + maaş talebi → aynı gün kabul → banka yazısı ve maaş yazısı → bir banka cevabı.
    let liste = vec![
        json!({"birimEvrakNo": 10, "tur": "Avukat Portal Haciz Talebi", "aciklama": "Banka Haczi Talebi, Maaş Haczi Talebi, ", "tip": "GLN", "onaylandigiTarih": "10/11/2026 09:00", "ekEvrakListesi": []}),
        json!({"birimEvrakNo": 11, "tur": "Tensip zaptı", "aciklama": "Karar/Kabul", "tip": "DOSYA", "onaylandigiTarih": "10/11/2026 15:00",
               "ekEvrakListesi": ek(format!("{EK}Banka Haczi Talebi, Maaş Haczi Talebi, "))}),
        json!({"birimEvrakNo": 12, "tur": "İcra Daireleri Haciz Tebliğ Yazısı", "aciklama": "", "tip": "DOSYA", "onaylandigiTarih": "10/11/2026 16:00", "ekEvrakListesi": []}),
        json!({"birimEvrakNo": 13, "tur": "Haciz Karar Yazısı", "aciklama": "", "tip": "GDN", "onaylandigiTarih": "11/11/2026 10:00", "ekEvrakListesi": []}),
        json!({"birimEvrakNo": 20, "tur": "89/1 Haciz İhbarnamesi Cevabı", "aciklama": "Kurum Tarafından Gelen Dönüş Yazısı mersule id = 90000000001", "tip": "GLN",
               "onaylandigiTarih": "12/11/2026 10:00", "ekEvrakListesi": [{"evrakId": "hz-c", "sira": 1, "ekTuru": "cevap.eyp"}]}),
    ];
    kayit::evrak_listesi_kaydet(c, d, &liste).unwrap();
    let teb_ekle = |c: &mut postgres::Client, no: i32, tur: &str, muhatap: &str, barkod: &str, gun: NaiveDate, e_teb: bool, durum: &str| {
        c.execute(
            "INSERT INTO tebligat_barkod (dosya_id, birim_evrak_no, tebligat_turu, evrak_aciklama, barkod, evrak_gunu, elektronik_tebligat, ptt_durumu, muhatap_adi, son_islem_zamani)
             VALUES ($1, $2, $3, $4, $5, $6::date, $7, $8, $9, ($6::date)::timestamp)",
            &[&d, &no, &tur, &format!("Elektronik Tebligat[3. Taraf {muhatap}]"), &barkod, &gun, &e_teb, &durum, &muhatap],
        )
        .unwrap();
    };
    teb_ekle(c, 14, "Banka (Haciz İhbarnamesi)", "ÖRNEK BANKASI A.Ş.", "90000000001", g(2026, 11, 10), true, teb::E_TEBLIG_DURUM_METNI);
    teb_ekle(c, 15, "Banka", "DENEME BANKASI A.Ş.", "90000000002", g(2026, 11, 10), true, teb::E_TEBLIG_DURUM_METNI);
    // Başka türde tebligat zincire girmez.
    teb_ekle(c, 16, "Ödeme Emri", "ZİNCİR DENEME", "90000000003", g(2026, 11, 10), false, "TESLİM EDİLDİ");

    let bugun = g(2026, 11, 14);
    let s = zincirleri_guncelle(c, Some(d), bugun).unwrap();
    assert_eq!(s, Sonuc { dosya: 1, zincir: 2, degisen: 2, silinen: 0 });
    let z = dosya_zincirleri(c, d, bugun).unwrap();
    let bul = |z: &Value, kalem: &str| z.as_array().unwrap().iter().find(|x| x["kalem"] == kalem).cloned().unwrap();
    let banka = bul(&z, "banka");
    assert_eq!((banka["anahtar"].as_str(), banka["karar"].as_str(), banka["tensip_no"].as_i64(), banka["yazi_no"].as_i64()), (Some("t10:banka"), Some("kabul"), Some(11), Some(12)));
    assert_eq!((banka["tebligat"].as_i64(), banka["teblig"].as_i64(), banka["cevap"].as_i64(), banka["durum"].as_str()), (Some(2), Some(2), Some(1), Some("cevap_bekleniyor")));
    // Cevabı gelmeyen bankanın tebliği 10.11 → cevap 20.11'e dek beklenir.
    assert_eq!((banka["bekleme"].as_str(), banka["bekleme_son_gun"].as_str(), banka["gecikti"].as_bool()), (Some("cevap"), Some("2026-11-20"), Some(false)));
    assert_eq!(banka["ayrinti"]["tebligatlar"][0]["cevap_no"].as_i64(), Some(20), "cevap tebligata barkodla bağlanır");
    assert_eq!(banka["ayrinti"]["tebligatlar"][1]["muhatap"].as_str(), Some("DENEME BANKASI A.Ş."));
    // Maaş: yazı 11.11; özel işveren sayılır, tebligat 7 gün içinde (18.11'e dek) beklenir.
    let maas = bul(&z, "maas");
    assert_eq!((maas["durum"].as_str(), maas["bekleme"].as_str(), maas["bekleme_son_gun"].as_str(), maas["kep"].as_bool()), (Some("tebligat_bekleniyor"), Some("tebligat"), Some("2026-11-18"), Some(false)));
    // Okurken gecikme bugüne göre hesaplanır (kayıt değişmeden).
    assert_eq!(bul(&dosya_zincirleri(c, d, g(2026, 11, 19)).unwrap(), "maas")["gecikti"].as_bool(), Some(true));
    // Yeniden hesap: değişiklik yoksa satıra dokunulmaz.
    let once: chrono::DateTime<chrono::Utc> = c.query_one("SELECT guncelleme FROM haciz_zincir WHERE dosya_id = $1 AND anahtar = 't10:maas'", &[&d]).unwrap().get(0);
    assert_eq!(zincirleri_guncelle(c, Some(d), bugun).unwrap(), Sonuc { dosya: 1, zincir: 2, degisen: 0, silinen: 0 });
    let sonra: chrono::DateTime<chrono::Utc> = c.query_one("SELECT guncelleme FROM haciz_zincir WHERE dosya_id = $1 AND anahtar = 't10:maas'", &[&d]).unwrap().get(0);
    assert_eq!(once, sonra);

    // Kamu çalışanı: borçlunun son SGK sorgusunda kamu çalışanı kaydı var → maaşta tebligat beklenmez, cevap yazıdan sayılır.
    let bag: i64 = c.query_one("SELECT id FROM dosya_taraf WHERE dosya_id = $1 AND rol = 'borclu'", &[&d]).unwrap().get(0);
    let sorgu: i64 = c
        .query_one("INSERT INTO borclu_sorgu (dosya_id, borclu_id, sorgu_turu, sorgulama_zamani) VALUES ($1, $2, 'sgk', now() - interval '2 days') RETURNING id", &[&d, &bag])
        .unwrap()
        .get(0);
    c.execute("INSERT INTO sorgu_sgk_alt (sorgu_id, alt_tur, durum) VALUES ($1, 'kamu_calisan', 'var')", &[&sorgu]).unwrap();
    assert_eq!(zincirleri_guncelle(c, Some(d), bugun).unwrap().degisen, 1);
    let maas = bul(&dosya_zincirleri(c, d, bugun).unwrap(), "maas");
    assert_eq!((maas["kep"].as_bool(), maas["durum"].as_str(), maas["bekleme"].as_str(), maas["bekleme_son_gun"].as_str()), (Some(true), Some("cevap_bekleniyor"), Some("cevap"), Some("2026-11-21")));
    // Daha yeni sorguda kamu kaydı yok → yeniden özel işveren sayılır.
    let sorgu2: i64 = c
        .query_one("INSERT INTO borclu_sorgu (dosya_id, borclu_id, sorgu_turu, sorgulama_zamani) VALUES ($1, $2, 'sgk', now()) RETURNING id", &[&d, &bag])
        .unwrap()
        .get(0);
    c.execute("INSERT INTO sorgu_sgk_alt (sorgu_id, alt_tur, durum) VALUES ($1, 'kamu_calisan', 'yok')", &[&sorgu2]).unwrap();
    zincirleri_guncelle(c, Some(d), bugun).unwrap();
    assert_eq!(bul(&dosya_zincirleri(c, d, bugun).unwrap(), "maas")["kep"].as_bool(), Some(false));

    // Maaş tebligatı çıkıp iade dönünce durum değişir; ikinci banka cevabı gelince banka zinciri tamamlanır.
    teb_ekle(c, 17, "Maaş (Haciz Müzekkeresi)", "ÖRNEK İNŞAAT LTD. ŞTİ.", "90000000004", g(2026, 11, 13), false, "İADE");
    kayit::evrak_listesi_kaydet(c, d, &[json!({"birimEvrakNo": 21, "tur": "89/1 Haciz İhbarnamesi Cevabı", "aciklama": "mersule id = 90000000002", "tip": "GLN",
                                              "onaylandigiTarih": "13/11/2026 11:00", "ekEvrakListesi": []})]).unwrap();
    assert_eq!(zincirleri_guncelle(c, Some(d), bugun).unwrap().degisen, 2);
    let z = dosya_zincirleri(c, d, bugun).unwrap();
    assert_eq!((bul(&z, "banka")["durum"].as_str(), bul(&z, "banka")["bekleme"].as_str(), bul(&z, "maas")["durum"].as_str(), bul(&z, "maas")["iade"].as_i64()),
               (Some("tamam"), None, Some("tebligat_iade"), Some(1)));

    // Eski kayıt (ek adları kaydedilmemiş liste) ve talepsiz işlem: ikinci dosya.
    let (d2, _) = dosya_kunyesi_kaydet(c, &rec("2026/962", "hz-2"), Some(YargiTuru::Icra.kod())).unwrap();
    for (no, tur, aciklama, zaman) in [
        (1, "Avukat Portal Haciz Talebi", "Araç Haczi Talebi, ", "2026-03-02 10:00"),
        (2, "Tensip zaptı", "Karar/Kabul", "2026-03-02 15:00"),
        (5, "Taşınmaz Şerh Ekleme Yazısı", "", "2026-04-01 10:00"),
    ] {
        c.execute("INSERT INTO evrak (dosya_id, birim_evrak_no, evrak_turu, aciklama, evrak_tarihi) VALUES ($1, $2, $3, $4, $5::text::timestamp)", &[&d2, &no, &tur, &aciklama, &zaman]).unwrap();
    }
    let s = zincirleri_guncelle(c, Some(d2), bugun).unwrap();
    assert_eq!((s.zincir, s.degisen), (2, 2));
    let z2 = dosya_zincirleri(c, d2, bugun).unwrap();
    let arac = bul(&z2, "arac");
    // Tensibin eki bilinmiyor: karar "belirsiz"; işlem gelmemiş ama gecikme sayılmaz.
    assert_eq!((arac["karar"].as_str(), arac["tensip_no"].as_i64(), arac["durum"].as_str(), arac["gecikti"].as_bool()), (Some("belirsiz"), None, Some("islem_bekleniyor"), Some(false)));
    let tasinmaz = bul(&z2, "tasinmaz");
    assert_eq!((tasinmaz["kaynak"].as_str(), tasinmaz["anahtar"].as_str(), tasinmaz["durum"].as_str(), tasinmaz["gecikti"].as_bool()), (Some("talepsiz"), Some("s5:tasinmaz"), Some("cevap_bekleniyor"), Some(true)));
    // Evrak silinince (liste yeniden okundu, evrak yok) zinciri de silinir.
    c.execute("DELETE FROM evrak WHERE dosya_id = $1 AND birim_evrak_no = 5", &[&d2]).unwrap();
    assert_eq!(zincirleri_guncelle(c, Some(d2), bugun).unwrap(), Sonuc { dosya: 1, zincir: 1, degisen: 0, silinen: 1 });

    // Belge okuma: indirilmiş tensip (UDF) okunur, içeriği saklanır ve zincir kesinleşir. İkinci dosyada talebin kararı
    // "belirsiz"di (ek adı yok); tensip okununca talep günü ve kalemle bağlanır: araç RET, gerekçesiyle.
    let udf = |alan: &str, deger: &str| {
        crate::udf_oku::deneme_udf(&format!(
            "<template format_id=\"1.7\"><content><![CDATA[{alan}]]></content><elements><field fieldName=\"{alan}\" startOffset=\"0\" length=\"{}\"/></elements><data><{alan}><![CDATA[{deger}]]></{alan}></data></template>",
            alan.len()
        ))
    };
    let tensip = udf("kararAciklama", "Dosya ve 02/03/2026 tarihli talep incelendi. 1-34ABC123 plakalı araca HACİZ konulması talebinin REDDİNE ARAÇ ÜÇÜNCÜ KİŞİYE DEVREDİLMİŞTİR. İİK. 16. Maddesi uyarınca karar verildi.");
    assert_eq!(belge_oku_kaydet(c, d2, 2, "Tensip zaptı", &tensip).unwrap(), Some("tensip"));
    // Okuyucusu olmayan türde belge kaydedilmez. Türü tanınıp çözülemeyen belge "okunamadi" diye işaretlenir: zincire
    // girmez ama yeniden İNDİRİLMEZ; okuyucu sürümü artınca bir kez daha denenir.
    assert_eq!(belge_oku_kaydet(c, d2, 3, "Tebliğ Mazbatası", &tensip).unwrap(), None);
    assert_eq!(belge_oku_kaydet(c, d2, 3, "Tensip zaptı", b"udf degil").unwrap(), Some("okunamadi"));
    assert_eq!(okunmus_evraklar(c, d2).unwrap(), [2, 3].into_iter().collect::<HashSet<i32>>());
    c.execute("UPDATE haciz_belge SET icerik = jsonb_set(icerik, '{surum}', '0') WHERE dosya_id = $1 AND birim_evrak_no = 3", &[&d2]).unwrap();
    assert_eq!(okunmus_evraklar(c, d2).unwrap(), [2].into_iter().collect::<HashSet<i32>>());
    assert_eq!(zincirleri_guncelle(c, Some(d2), bugun).unwrap().degisen, 1);
    let arac = bul(&dosya_zincirleri(c, d2, bugun).unwrap(), "arac");
    assert_eq!((arac["karar"].as_str(), arac["tensip_no"].as_i64(), arac["durum"].as_str()), (Some("ret"), Some(2), Some("reddedildi")));
    assert_eq!((arac["ayrinti"]["gerekce"].as_str(), arac["ayrinti"]["konular"][0].as_str()), (Some("ARAÇ ÜÇÜNCÜ KİŞİYE DEVREDİLMİŞTİR"), Some("34ABC123")));
    // İlk dosyada talep okunur: üç banka isteniyor, iki tebligat çıkmış → biri bekleniyor; maaş kamu değil (özel).
    let talep = udf("talepAciklama", "1-ÖRNEK BANKASI A.Ş.,DENEME BANKASI A.Ş.,ÜÇÜNCÜ BANKA A.Ş. nın Vadesiz hesap türlerine, doğmuş ve doğacak hak ve alacaklarına haciz konulması için 89/1 haciz ihbarnamesi gönderilmesini, 2-ÖRNEK İNŞAAT LTD. ŞTİ. ' de Çalışan Özel durumuna göre maaşının 1/4 üne, tazminatlarının tamamına,(Adres:X) haciz konulmasını talep ederim.");
    assert_eq!(belge_oku_kaydet(c, d, 10, "Avukat Portal Haciz Talebi", &talep).unwrap(), Some("talep"));
    // Yeniden okuma kaydı yeniler (tek satır kalır).
    assert_eq!(belge_oku_kaydet(c, d, 10, "Avukat Portal Haciz Talebi", &talep).unwrap(), Some("talep"));
    assert_eq!(c.query_one("SELECT count(*) FROM haciz_belge WHERE dosya_id = $1", &[&d]).unwrap().get::<_, i64>(0), 1);
    zincirleri_guncelle(c, Some(d), bugun).unwrap();
    let z = dosya_zincirleri(c, d, bugun).unwrap();
    let banka = bul(&z, "banka");
    assert_eq!((banka["durum"].as_str(), banka["bekleme"].as_str(), banka["ayrinti"]["muhatap_beklenen"].as_i64(), banka["tebligat"].as_i64()),
               (Some("tebligat_bekleniyor"), Some("tebligat"), Some(3), Some(2)));
    assert_eq!(banka["ayrinti"]["konular"].as_array().map(|a| a.len()), Some(3));
    assert_eq!(bul(&z, "maas")["ayrinti"]["konular"][0].as_str(), Some("ÖRNEK İNŞAAT LTD. ŞTİ."));

    // Araç: mahrumiyet evrakı (UYAP'ın PDF'i) okunur. Talep reddedildiği için işlem talepsiz zincirdir; içerik "eklenmiştir"
    // dediğinden haciz uygulanmış görünür, plakası belgeden gelir. Sonra kaldırma evrakı gelince haciz kalkar.
    let pdf = |metin: &str| {
        use std::io::Write as _;
        let mut sikistir = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::default());
        sikistir.write_all(format!("BT ({metin}) Tj ET").as_bytes()).unwrap();
        let mut p = b"%PDF-1.4\n1 0 obj\n<< /Length 0 /Filter /FlateDecode >>\nstream\n".to_vec();
        p.extend(sikistir.finish().unwrap());
        p.extend_from_slice(b"\nendstream\nendobj\n");
        p
    };
    for (no, zaman) in [(7, "2026-04-02 10:00"), (8, "2026-09-17 14:00")] {
        c.execute("INSERT INTO evrak (dosya_id, birim_evrak_no, evrak_turu, aciklama, evrak_tarihi) VALUES ($1, $2, 'Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı', '', $3::text::timestamp)", &[&d2, &no, &zaman]).unwrap();
    }
    const MAHRUMIYET: &str = "Taşıt Mahrumiyet Ekleme/Kaldırma Evrakı";
    assert_eq!(belge_oku_kaydet(c, d2, 7, MAHRUMIYET, &pdf("Plakalar: 34ABC123 UYAP - TNB entegrasyonu kapsaminda mahrumiyet eklenmistir. Tarih: 02/04/2026 10:00")).unwrap(), Some("mahrumiyet"));
    // Çözülemeyen (ne ekleme ne kaldırma) ve PDF olmayan belge "okunamadi": zincirde yalnız "işlem evrakı var" kalır.
    assert_eq!(belge_oku_kaydet(c, d2, 8, MAHRUMIYET, &pdf("Baska bir belge")).unwrap(), Some("okunamadi"));
    assert_eq!(belge_oku_kaydet(c, d2, 8, MAHRUMIYET, b"pdf degil").unwrap(), Some("okunamadi"));
    zincirleri_guncelle(c, Some(d2), bugun).unwrap();
    let talepsiz_arac = |c: &mut postgres::Client| -> Vec<Value> {
        dosya_zincirleri(c, d2, bugun).unwrap().as_array().unwrap().iter().filter(|x| x["kaynak"] == "talepsiz" && x["kalem"] == "arac").cloned().collect()
    };
    let t = talepsiz_arac(c);
    // İki evrak iki ayrı günde: iki talepsiz zincir. Okunan "uygulandı"; okunmayan yalnız "işlem evrakı var".
    assert_eq!(t.iter().map(|x| (x["durum"].as_str().unwrap().to_string(), x["ayrinti"]["islem_sonucu"].as_str().map(str::to_string))).collect::<Vec<_>>(),
               vec![("tamam".to_string(), Some("uygulandi".to_string())), ("islem_yapildi".to_string(), None)]);
    assert_eq!(t[0]["ayrinti"]["konular"][0].as_str(), Some("34ABC123"));
    // Kaldırma evrakı okununca aynı plakanın zincirine bağlanır ve haciz kalkmış görünür.
    assert_eq!(belge_oku_kaydet(c, d2, 8, MAHRUMIYET, &pdf("Plakalar: 34ABC123 uzerine konulan mahrumiyet kaldirilmistir. Tarih: 17/09/2026 14:00")).unwrap(), Some("mahrumiyet"));
    zincirleri_guncelle(c, Some(d2), bugun).unwrap();
    let t = talepsiz_arac(c);
    assert_eq!((t.len(), t[0]["durum"].as_str(), t[0]["yazi_sayisi"].as_i64(), t[0]["ayrinti"]["islem_sonucu"].as_str()), (1, Some("kaldirildi"), Some(2), Some("kaldirildi")));

    // Öteki işlem evrakları (dördüncü dosya): taşınmaz + posta çeki talebi kabul edilmiş; şerh yazısı, iki genel yazı
    // (biri adres yazısı, öteki PTT'ye posta çeki yazısı), alacak haczi evrakı, SGK raporu ve bir banka cevabı.
    let (d4, _) = dosya_kunyesi_kaydet(c, &rec("2026/964", "hz-4"), Some(YargiTuru::Icra.kod())).unwrap();
    let satir = |no: i32, tur: &str, aciklama: &str, zaman: &str, ekler: Value| {
        json!({"birimEvrakNo": no, "tur": tur, "aciklama": aciklama, "tip": "DOSYA", "onaylandigiTarih": zaman, "ekEvrakListesi": ekler})
    };
    kayit::evrak_listesi_kaydet(c, d4, &[
        satir(1, "Avukat Portal Haciz Talebi", "Gayrimenkul Haczi Talebi, Posta Çeki Haczi Talebi, ", "27/10/2026 09:00", json!([])),
        satir(2, "Tensip zaptı", "Karar/Kabul", "27/10/2026 14:00", ek(format!("{EK}Gayrimenkul Haczi Talebi, Posta Çeki Haczi Talebi, "))),
        satir(3, "Taşınmaz Şerh Ekleme Yazısı", "", "27/10/2026 16:00", json!([])),
        satir(4, "İcra Dairesi Genel Yazı", "", "28/10/2026 10:00", json!([])),
        satir(5, "İcra Dairesi Genel Yazı", "", "29/10/2026 10:00", json!([])),
        satir(6, "Dosya Alacağına Haciz Ekleme Evrakı", "", "30/10/2026 09:00", json!([])),
        satir(7, "SGK Haciz Ekleme Raporu", "", "30/10/2026 09:30", json!([])),
        satir(8, "89/1 Haciz İhbarnamesi Cevabı", "Kurum Tarafından Gelen Dönüş Yazısı mersule id = 90000000077", "02/11/2026 10:00", json!([{"evrakId": "hz4-c", "sira": 1, "ekTuru": "cevap.pdf"}])),
    ]).unwrap();
    c.execute("INSERT INTO tebligat_barkod (dosya_id, birim_evrak_no, tebligat_turu, evrak_aciklama, barkod, evrak_gunu, elektronik_tebligat, ptt_durumu, muhatap_adi, son_islem_zamani)
               VALUES ($1, 9, 'Banka', 'Elektronik Tebligat[3. Taraf ÖRNEK BANKASI A.Ş.]', '90000000077', $2::date, true, $3, 'ÖRNEK BANKASI A.Ş.', ($2::date)::timestamp)",
              &[&d4, &g(2026, 10, 30), &teb::E_TEBLIG_DURUM_METNI]).unwrap();
    // Okunmadan: posta çekinde ilk genel yazı ADAY; alacak ve SGK'da ekleme evrakı olduğu için haciz uygulanmış sayılır.
    zincirleri_guncelle(c, Some(d4), bugun).unwrap();
    let z4 = dosya_zincirleri(c, d4, bugun).unwrap();
    assert_eq!((bul(&z4, "posta_ceki")["yazi_no"].as_i64(), bul(&z4, "posta_ceki")["yazi_aday"].as_bool()), (Some(4), Some(true)));
    assert_eq!((bul(&z4, "alacak")["durum"].as_str(), bul(&z4, "sgk")["durum"].as_str(), bul(&z4, "alacak")["ayrinti"]["islem_sonucu"].as_str()), (Some("tamam"), Some("tamam"), None));
    assert_eq!(bul(&z4, "tasinmaz")["ayrinti"]["konular"].as_array().map(|a| a.len()), Some(0));
    let serbest = |metin: &str| crate::udf_oku::deneme_udf(&format!("<template format_id=\"1.8\"><content><![CDATA[{metin}]]></content></template>"));
    let serh = crate::udf_oku::deneme_udf(
        "<template format_id=\"1.7\"><content><![CDATA[x]]></content><elements></elements><data><tarih>27/10/2026</tarih><serh>İcrai Haciz</serh>\
         <TabloXb><rowXb/><rowXc><siraNo>1</siraNo><ili_ilcesi>DENİZLİ / PAMUKKALE</ili_ilcesi><mah_Koy>ÖRNEK K</mah_Koy><adaNo/><parsel>1234</parsel><bagimsizBolum/></rowXc></TabloXb></data></template>",
    );
    assert_eq!(belge_oku_kaydet(c, d4, 3, "Taşınmaz Şerh Ekleme Yazısı", &serh).unwrap(), Some("serh_yazisi"));
    let adres_yazisi = serbest("\tT.C.\n\t1. İCRA DAİRESİ\n\t2026/964 ESAS\n\nÖRNEK VERGİ DAİRESİ\n\nALACAKLI : X\n\nBorçlunun adres bilgilerinin bildirilmesi rica olunur.");
    let posta_yazisi = serbest("\tT.C.\n\t1. İCRA DAİRESİ\n\t2026/964 ESAS\t29/10/2026\n\nDENİZLİ PTT MÜDÜRLÜĞÜ\n\nALACAKLI : X\nBORÇLU : Y\n\nBorçlu adına yapılan sorgulama sonucu posta çeki hesabı olduğu tespit edilmiştir. Maaş hesabı hariç olmak üzere haczi ile bloke altına alınmasına karar verilmiştir.");
    assert_eq!(belge_oku_kaydet(c, d4, 4, "İcra Dairesi Genel Yazı", &adres_yazisi).unwrap(), Some("muzekkere"));
    assert_eq!(belge_oku_kaydet(c, d4, 5, "İcra Dairesi Genel Yazı", &posta_yazisi).unwrap(), Some("muzekkere"));
    assert_eq!(belge_oku_kaydet(c, d4, 6, "Dosya Alacağına Haciz Ekleme Evrakı",
                                &pdf("Tarih:30/10/2026 09:00Birim Adi - Dosya No:DENEME 2. Icra Dairesi - 2024/4567Haciz1.000,00 TLdosyalardaki alacaklari uzerine haciz konulmustur.")).unwrap(), Some("alacak"));
    assert_eq!(belge_oku_kaydet(c, d4, 7, "SGK Haciz Ekleme Raporu", &pdf("Haciz Tarihi : 29/10/2026 SGK Kayitlarina Yukaridaki Bilgiler Dogrultusunca Haciz Eklenmistir.")).unwrap(), Some("sgk"));
    // Banka cevabı: metni çıkmayan belge (yazı tipi yok / taranmış) okunamaz; gerçek PDF'ten sonuç çıkar.
    assert_eq!(belge_oku_kaydet(c, d4, 8, "89/1 Haciz İhbarnamesi Cevabı", &pdf("x")).unwrap(), Some("okunamadi"));
    let cevap = crate::pdf_metin::deneme_pdf(&["Sayin Mudurluk,", "Ilgi yaziniz incelenmis olup borclunun bankamiz nezdinde hak ve alacagi yoktur.", "Bilgilerinize arz ederiz."]);
    assert_eq!(belge_oku_kaydet(c, d4, 8, "89/1 Haciz İhbarnamesi Cevabı", &cevap).unwrap(), Some("banka_cevap"));
    assert_eq!(okunmus_evraklar(c, d4).unwrap(), (3..=8).collect::<HashSet<i32>>());
    zincirleri_guncelle(c, Some(d4), bugun).unwrap();
    let z4 = dosya_zincirleri(c, d4, bugun).unwrap();
    // Taşınmaz: konu şerh yazısından. Posta çeki: adres yazısı adaylıktan düştü, PTT yazısı KESİN; konu PTT müdürlüğü.
    assert_eq!(bul(&z4, "tasinmaz")["ayrinti"]["konular"][0].as_str(), Some("DENİZLİ / PAMUKKALE / ÖRNEK / 1234"));
    let posta = bul(&z4, "posta_ceki");
    assert_eq!((posta["yazi_no"].as_i64(), posta["yazi_aday"].as_bool(), posta["durum"].as_str(), posta["ayrinti"]["konular"][0].as_str()),
               (Some(5), Some(false), Some("yazi_gonderildi"), Some("DENİZLİ PTT MÜDÜRLÜĞÜ")));
    // Alacak ve SGK: içerik "eklenmiştir" diyor; hedef dosya ve haciz günü belgeden.
    let alacak = bul(&z4, "alacak");
    assert_eq!((alacak["ayrinti"]["islem_sonucu"].as_str(), alacak["ayrinti"]["konular"][0].as_str(), alacak["ayrinti"]["haciz_gunu"].as_str()),
               (Some("uygulandi"), Some("DENEME 2. Icra Dairesi - 2024/4567"), Some("2026-10-30")));
    let sgk = bul(&z4, "sgk");
    assert_eq!((sgk["durum"].as_str(), sgk["ayrinti"]["islem_sonucu"].as_str(), sgk["ayrinti"]["haciz_gunu"].as_str()), (Some("tamam"), Some("uygulandi"), Some("2026-10-29")));
    // Banka: cevabın sonucu tebligatın satırında; tek tebligatın cevabı olumsuz → "hesap yok".
    let banka = bul(&z4, "banka");
    assert_eq!((banka["durum"].as_str(), banka["ayrinti"]["islem_sonucu"].as_str(), banka["ayrinti"]["tebligatlar"][0]["cevap_sonucu"].as_str()),
               (Some("tamam"), Some("hesap_yok"), Some("yok")));

    // Evrak listesi olmayan dosyada (yalnız tebligat kaydı) zincir kurulmaz.
    let (d3, _) = dosya_kunyesi_kaydet(c, &rec("2026/963", "hz-3"), Some(YargiTuru::Icra.kod())).unwrap();
    c.execute("INSERT INTO tebligat_barkod (dosya_id, birim_evrak_no, tebligat_turu, evrak_aciklama, barkod, evrak_gunu, elektronik_tebligat) VALUES ($1, 1, 'Banka', 'Elektronik Tebligat[3. Taraf X BANKASI]', '90000000009', $2, true)",
              &[&d3, &g(2026, 11, 1)]).unwrap();
    assert_eq!(zincirleri_guncelle(c, Some(d3), bugun).unwrap(), Sonuc::default());

    // Hepsi birden: üç dosyanın ikisi hesaplanır; özet sayımı.
    let hepsi = zincirleri_guncelle(c, None, bugun).unwrap();
    assert!(hepsi.dosya >= 2 && hepsi.zincir >= 3, "{hepsi:?}");
    let o = ozet(c, bugun).unwrap();
    assert!(o["zincir"].as_i64().unwrap() >= 3 && o["dosya"].as_i64().unwrap() >= 2);
    let kirilim = o["kirilim"].as_array().unwrap();
    assert!(kirilim.iter().any(|k| k["durum"] == "tebligat_iade" && k["kalem"] == "maas" && k["adet"].as_i64() >= Some(1)));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gerçek veriyle elle sınama: büro veritabanı yedeğinin GEÇİCİ KOPYASI üzerinde çalışır; canlıya bağlanmaz.
    ///   `CU_KOPYA_PG`    = "host=127.0.0.1 port=54555 user=postgres dbname=kopya" (yedek buraya açılmış olmalı;
    ///                      yöntem: hafıza notu "buro-db-inceleme"). Bekleyen şemalar KOPYAYA uygulanır.
    ///   `CU_ORNEK_LISTE` = (isteğe bağlı) gerçek evrak listesi yanıtlarının klasörü; eşleşen dosyalara ek adlarıyla
    ///                      yazılır (eski kayıtlarda ek adı yok: tensip talebe bağlanamaz, karar "belirsiz" kalır).
    ///   `CU_BUGUN`       = (isteğe bağlı) "YYYY-AA-GG"; verilmezse bugün.
    /// Yalnız sayılar yazdırılır (ad, dosya no yok).
    /// `cargo test --lib icra_haciz_kayit::tests::gercek_kopya -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn gercek_kopya() {
        let url = std::env::var("CU_KOPYA_PG").expect("CU_KOPYA_PG verilmeli");
        assert!(url.contains("dbname=kopya"), "yalnız geçici kopyaya bağlanılır");
        let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
        println!("uygulanan şema sayısı: {}", crate::veritabani::sema_uygula(&mut c).unwrap());
        let bugun = std::env::var("CU_BUGUN").ok().and_then(|g| NaiveDate::parse_from_str(&g, "%Y-%m-%d").ok()).unwrap_or_else(|| chrono::Local::now().date_naive());
        let mut listeli: Vec<i64> = Vec::new();
        if let Ok(klasor) = std::env::var("CU_ORNEK_LISTE") {
            for p in std::fs::read_dir(&klasor).unwrap().filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|u| u == "json")) {
                let v: Value = serde_json::from_slice(&std::fs::read(&p).unwrap()).unwrap();
                let sayfalar: Vec<Value> = match v {
                    Value::Array(a) => a,
                    o => vec![o],
                };
                let duz: Vec<Value> = sayfalar.iter().flat_map(teb::evraklari_duzle).collect();
                // Dosyayı bul: listedeki ilk sekiz (evrak no, tür) çiftinin hepsi aynı dosyada.
                let ciftler: Vec<(i32, String)> = duz
                    .iter()
                    .filter_map(|e| Some((i32::try_from(e.get("birimEvrakNo")?.as_i64()?).ok()?, e.get("tur")?.as_str()?.trim().to_string())))
                    .take(8)
                    .collect();
                let (nolar, turler): (Vec<i32>, Vec<String>) = ciftler.iter().cloned().unzip();
                let bulunan: Vec<i64> = c
                    .query(
                        "SELECT e.dosya_id FROM evrak e JOIN unnest($1::int[], $2::text[]) AS u(no, tur) ON e.birim_evrak_no = u.no AND btrim(e.evrak_turu) = u.tur
                          GROUP BY e.dosya_id HAVING count(*) = $3",
                        &[&nolar, &turler, &(ciftler.len() as i64)],
                    )
                    .unwrap()
                    .iter()
                    .map(|s| s.get(0))
                    .collect();
                if bulunan.len() == 1 {
                    crate::icra_kayit::evrak_listesi_kaydet(&mut c, bulunan[0], &duz).unwrap();
                    listeli.push(bulunan[0]);
                } else {
                    println!("liste eşleşmedi: {} aday dosya", bulunan.len());
                }
            }
            println!("ek adlarıyla yeniden yazılan dosya: {}", listeli.len());
        }
        let t0 = std::time::Instant::now();
        let s = zincirleri_guncelle(&mut c, None, bugun).unwrap();
        println!("HESAP: {s:?} | süre {:.1} sn | bugün {bugun}", t0.elapsed().as_secs_f32());
        let t1 = std::time::Instant::now();
        let s2 = zincirleri_guncelle(&mut c, None, bugun).unwrap();
        println!("YENİDEN: {s2:?} | süre {:.1} sn", t1.elapsed().as_secs_f32());
        assert_eq!((s2.degisen, s2.silinen), (0, 0), "ikinci hesap hiçbir satırı değiştirmemeli");
        let yaz = |c: &mut postgres::Client, baslik: &str, sql: &str| {
            println!("--- {baslik}");
            for r in c.query(sql, &[]).unwrap() {
                let h: Vec<String> = (0..r.len()).map(|i| r.try_get::<_, String>(i).or_else(|_| r.try_get::<_, i64>(i).map(|x| x.to_string())).unwrap_or_else(|_| "-".into())).collect();
                println!("  {}", h.join(" | "));
            }
        };
        yaz(&mut c, "kaynak × kalem × durum", "SELECT kaynak, kalem, durum, count(*) FROM haciz_zincir GROUP BY 1, 2, 3 ORDER BY 1, 2, 4 DESC");
        yaz(&mut c, "portal talepleri: karar", "SELECT coalesce(karar, '(karar yok)'), count(*), count(DISTINCT (dosya_id, talep_evrak_no)) FROM haciz_zincir WHERE kaynak = 'portal' GROUP BY 1 ORDER BY 2 DESC");
        let g = bugun.format("%Y-%m-%d").to_string();
        yaz(&mut c, "beklenenler: ne × gecikti (kesin olanlar)",
            &format!("SELECT bekleme, CASE WHEN bekleme_kesin AND bekleme_son_gun < date '{g}' THEN 'gecikti' WHEN bekleme_kesin THEN 'süresi var' ELSE 'kesin değil' END, count(*)
                        FROM haciz_zincir WHERE bekleme IS NOT NULL GROUP BY 1, 2 ORDER BY 1, 2"));
        yaz(&mut c, "son 60 günde başlayan beklenenler (asıl iş listesi adayı)",
            &format!("SELECT kalem, bekleme, CASE WHEN bekleme_kesin AND bekleme_son_gun < date '{g}' THEN 'gecikti' ELSE 'bekliyor' END, count(*)
                        FROM haciz_zincir WHERE bekleme IS NOT NULL AND bekleme_baslangic >= date '{g}' - 60 GROUP BY 1, 2, 3 ORDER BY 1, 2, 3"));
        yaz(&mut c, "tebligat bağlama: zincire bağlanan / kapsamdaki banka + maaş tebligatı",
            "SELECT (SELECT sum(tebligat_sayisi) FROM haciz_zincir)::bigint,
                    (SELECT count(*) FROM tebligat_barkod t WHERE (t.tebligat_turu LIKE 'Banka%' OR t.tebligat_turu LIKE 'Maaş%') AND t.evrak_gunu IS NOT NULL
                        AND EXISTS (SELECT 1 FROM evrak e WHERE e.dosya_id = t.dosya_id))::bigint");
        yaz(&mut c, "cevap bağlama: barkodla tebligata bağlanan / bağlanamayan (zincirde) / listedeki banka cevabı evrakı",
            "SELECT (SELECT count(*) FROM haciz_zincir z, jsonb_array_elements(z.ayrinti->'tebligatlar') t WHERE t->>'cevap_no' IS NOT NULL)::bigint,
                    (SELECT coalesce(sum(jsonb_array_length(ayrinti->'cevaplar')), 0) FROM haciz_zincir WHERE kalem = 'banka')::bigint,
                    (SELECT count(*) FROM evrak WHERE evrak_turu IN ('89/1 Haciz İhbarnamesi Cevabı', 'Bankadan Gelen Cevap Yazısı'))::bigint");
        yaz(&mut c, "talepsiz zincirlerde yazısız tebligat (yazısı listede olmayan)",
            "SELECT kalem, count(*) FILTER (WHERE yazi_sayisi = 0 AND tebligat_sayisi > 0), count(*) FROM haciz_zincir WHERE kaynak = 'talepsiz' AND kalem IN ('banka', 'maas') GROUP BY 1");
        yaz(&mut c, "kamu çalışanı sayılan maaş zinciri", "SELECT count(*) FILTER (WHERE kep), count(*) FROM haciz_zincir WHERE kalem = 'maas'");
        if !listeli.is_empty() {
            let idler = listeli.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(",");
            yaz(&mut c, "ek adları bilinen dosyalarda portal talepleri: kalem × karar × durum",
                &format!("SELECT kalem, coalesce(karar, '(karar yok)'), durum, count(*) FROM haciz_zincir WHERE kaynak = 'portal' AND dosya_id IN ({idler}) GROUP BY 1, 2, 3 ORDER BY 1, 2, 3"));
        }
    }
}
