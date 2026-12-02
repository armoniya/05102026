//! Rolümüz ve dosya bağları (28.11.2026, şema 0023).
//!
//! **Rol.** Vekili olduğumuz taraf `dosya_taraf.bizim_vekil` ile işaretlenir: büro ayarındaki avukat adlarından biri
//! tarafın vekil metninde tam kelimelerle geçer (`icra_dosyalar::vekillerde_avukat_var`, Dosya Listesi'nin "Rolüm"
//! hesabıyla aynı kural). İşaretler taraflar yazıldıktan sonra o dosya için, avukat listesi değişince bütün dosyalar
//! için yeniden hesaplanır; UYAP'a istek gitmez.
//!
//! **Bağ.** Bizim alacaklı vekili olduğumuz açık takip dosyası (ana) ile şu açık dosyalar bağlanır (`dosya_bag`):
//!   * talimat:     talimat dosyası, orada da alacaklı vekiliyiz (satışı biz yaparız);
//!   * diger_haciz: orada diğer haciz alacaklısı vekiliyiz (genelde satış dosyası; satışı başkası yapar);
//!   * rehin:       orada rehin / ipotek alacaklısı vekiliyiz;
//!   * iflas:       iflas dosyası, orada alacaklı vekiliyiz.
//!
//! Koşul (kullanıcı kararı 28.11.2026): ana dosyadaki alacaklı müvekkillerimizden **en az biri** bağlı dosyada da
//! müvekkilimiz ve ana dosyanın borçlusu bağlı dosyada da borçlu. Kapalı dosya bağlanmaz. Borçlu kimlikle (TCKN /
//! MERSİS / vergi no; aynı taraf kaydı) eşleşirse bağ kendiliğinden geçerli, yalnız adla eşleşirse kullanıcı onayı
//! bekler. Talimat dosyasında ayrıca evrak listesindeki "İcra Dairesi Talimat Gönderme Yazısı"nın gönderen yeri ve
//! dosya numarası ana dosyayı doğrudan gösterir (`talimat_asil_yaz`).

use std::collections::HashMap;

use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_dosyalar::{avukat_adlari, avukat_anahtarlari, vekillerde_avukat_var};
use crate::icra_tebligat as teb;

/// Taraf güncellemesinde dosyanın evrak listesi de istensin mi (SQL koşulu; `d`: dosya takma adı). Açık dosyada:
/// talimatın asıl dosyasına hiç bakılmadıysa, ya da diğer haciz / rehin alacaklısı ya da talimat alacaklısı vekili
/// olduğumuz dosyada (bağlı dosya adayı; satış evrakı aranır) liste hiç okunmadıysa ya da bir haftadan eskiyse.
pub fn evrak_gerekli_sql(d: &str) -> String {
    format!(
        "({d}.durum_kod = 0 AND (({d}.tur_kod = 1 AND {d}.talimat_asil_zamani IS NULL)
          OR (({d}.evrak_listesi_zamani IS NULL OR {d}.evrak_listesi_zamani < now() - interval '7 days')
              AND EXISTS (SELECT 1 FROM dosya_taraf z WHERE z.dosya_id = {d}.id AND z.bizim_vekil AND z.uyapta_gorulmedi IS NULL
                           AND (z.rol LIKE '%haciz%' OR z.rol LIKE '%rehin%' OR z.rol LIKE '%ipotek%'
                                OR ({d}.tur_kod = 1 AND z.rol = 'alacakli'))))))"
    )
}

/// Talimat dosyalarının UYAP tür kodu (`dosya.tur_kod`).
pub const TALIMAT_TUR_KOD: i32 = 1;
/// Asıl dosyayı gösteren evrakın türü (evrak listesi `tur`).
pub const TALIMAT_YAZISI: &str = "İcra Dairesi Talimat Gönderme Yazısı";

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

// ── Rol işaretleri ──────────────────────────────────────────────────────────────────────────────

/// Verilen dosyalarda (None: bütün dosyalarda) taraf ad anahtarlarını ve "bizim vekil" işaretlerini yeniden hesaplar.
/// Döner: işareti değişen taraf bağı sayısı.
pub fn rolleri_isaretle<C: GenericClient>(c: &mut C, dosyalar: Option<&[i64]>) -> Result<usize, String> {
    ad_anahtarlarini_yaz(c, dosyalar)?;
    let adlar = avukat_anahtarlari(&avukat_adlari(c)?);
    let kapsam = dosyalar.map(<[i64]>::to_vec);
    // Taraf bağı → (şimdiki işaret, vekil metni). Vekili olmayan bağ da gelir (işareti düşürmek için).
    let satirlar = c
        .query(
            "SELECT x.id, x.bizim_vekil,
                    COALESCE(string_agg(btrim(v.ad || ' ' || v.soyad), ', ' ORDER BY dv.id), '')
               FROM dosya_taraf x
               LEFT JOIN dosya_taraf_vekiller dv ON dv.dosyataraf_id = x.id
               LEFT JOIN vekil v ON v.id = dv.vekil_id
              WHERE $1::bigint[] IS NULL OR x.dosya_id = ANY($1)
              GROUP BY x.id, x.bizim_vekil",
            &[&kapsam],
        )
        .map_err(hata)?;
    let (mut ac, mut kapa) = (Vec::<i64>::new(), Vec::<i64>::new());
    for s in &satirlar {
        let (id, simdi, vekiller): (i64, bool, String) = (s.get(0), s.get(1), s.get(2));
        let olmali = !adlar.is_empty() && vekillerde_avukat_var(&vekiller, &adlar);
        if olmali && !simdi {
            ac.push(id);
        } else if !olmali && simdi {
            kapa.push(id);
        }
    }
    c.execute("UPDATE dosya_taraf SET bizim_vekil = true WHERE id = ANY($1)", &[&ac]).map_err(hata)?;
    c.execute("UPDATE dosya_taraf SET bizim_vekil = false WHERE id = ANY($1)", &[&kapa]).map_err(hata)?;
    c.execute("UPDATE dosya SET rol_zamani = now() WHERE $1::bigint[] IS NULL OR id = ANY($1)", &[&kapsam]).map_err(hata)?;
    Ok(ac.len() + kapa.len())
}

/// Verilen dosyaların (None: bütün) taraflarının `ad_anahtari` alanını günceller (yalnız değişenler yazılır).
fn ad_anahtarlarini_yaz<C: GenericClient>(c: &mut C, dosyalar: Option<&[i64]>) -> Result<(), String> {
    let kapsam = dosyalar.map(<[i64]>::to_vec);
    let satirlar = c
        .query(
            "SELECT t.id, t.tur, t.ad, t.soyad, t.unvan, t.ad_anahtari FROM taraf t
              WHERE $1::bigint[] IS NULL
                 OR EXISTS (SELECT 1 FROM dosya_taraf x WHERE x.taraf_id = t.id AND x.dosya_id = ANY($1))",
            &[&kapsam],
        )
        .map_err(hata)?;
    let (mut idler, mut anahtarlar) = (Vec::<i64>::new(), Vec::<String>::new());
    for s in &satirlar {
        let (tur, ad, soyad, unvan): (String, String, String, String) = (s.get(1), s.get(2), s.get(3), s.get(4));
        let a = teb::ad_anahtari_taraf(&tur, &ad, &soyad, &unvan);
        if a != s.get::<_, String>(5) {
            idler.push(s.get(0));
            anahtarlar.push(a);
        }
    }
    if !idler.is_empty() {
        c.execute(
            "UPDATE taraf t SET ad_anahtari = y.a FROM unnest($1::bigint[], $2::text[]) AS y(id, a) WHERE t.id = y.id",
            &[&idler, &anahtarlar],
        )
        .map_err(hata)?;
    }
    Ok(())
}

// ── Talimatın asıl dosyası ──────────────────────────────────────────────────────────────────────

/// Evrak listesi yanıtından (`list_dosya_evraklar.ajx`: {"tumEvraklar": {"<no>(…)": [evrak…]}}) talimat gönderme
/// yazısının gönderen yeri ve dosya numarası. Birden çok yazı varsa en eskisi (ilk gönderilen) alınır.
pub fn talimat_asil_coz(evrak_listesi: &Value) -> Option<(String, String)> {
    // UYAP yanıtı ({"tumEvraklar": {...}}) ya da düzleştirilmiş evrak dizisi (`icra_guncelle::evrak_listesi`).
    let gruplu = evrak_listesi
        .get("tumEvraklar")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|m| m.values())
        .filter_map(Value::as_array)
        .flatten();
    let duz = evrak_listesi.as_array().into_iter().flatten();
    let mut yazilar: Vec<&Value> = gruplu
        .chain(duz)
        .filter(|e| teb::tr_kucuk(e["tur"].as_str().unwrap_or("")).trim() == teb::tr_kucuk(TALIMAT_YAZISI))
        .collect();
    yazilar.sort_by_key(|e| e["birimEvrakNo"].as_i64().unwrap_or(i64::MAX));
    yazilar.into_iter().find_map(|e| {
        let yer = e["gonderenYerKisi"].as_str().unwrap_or("").trim().to_string();
        let no = e["gonderenDosyaNo"].as_str().or(e["gonderenSayi"].as_str()).unwrap_or("").trim().to_string();
        (!yer.is_empty() && !no.is_empty()).then_some((yer, no))
    })
}

/// Talimat dosyasının evrak listesi okundu: asıl dosya bilgisini yazar (bulunamadıysa boş; yine de okundu sayılır).
pub fn talimat_asil_yaz<C: GenericClient>(c: &mut C, dosya: i64, evrak_listesi: &Value) -> Result<Option<(String, String)>, String> {
    let asil = talimat_asil_coz(evrak_listesi);
    let (yer, no) = asil.clone().unwrap_or_default();
    c.execute(
        "UPDATE dosya SET talimat_asil_birim = $2, talimat_asil_no = $3, talimat_asil_zamani = now() WHERE id = $1",
        &[&dosya, &yer, &no],
    )
    .map_err(hata)?;
    baglari_hesapla(c, Some(&[dosya]))?;
    Ok(asil)
}

// ── Satış başladı mı ────────────────────────────────────────────────────────────────────────────

/// Satış işlemlerinin başladığını gösteren evrak türleri (Türkçe küçük harf, ASCII; evrak türü ya da açıklamada geçer).
/// Kesin değil: bulunan evrak kullanıcının onayına sunulur (kullanıcı kararı 28.11.2026).
pub const SATIS_KALIPLARI: &[&str] =
    &["satis tale", "kiymet takdir", "satis ilan", "satisa arz", "ihale", "satis sartname", "satis kararı", "satis karari", "satis avans", "satis gider"];

/// Evrak türü / açıklaması satış evrakı mı?
pub fn satis_evraki_mi(tur: &str, aciklama: &str) -> bool {
    let m = teb::tr_kucuk(&format!("{tur} {aciklama}"));
    SATIS_KALIPLARI.iter().any(|k| m.contains(&teb::tr_kucuk(k)))
}

/// Dosyanın kayıtlı evrakına (`evrak` tablosu) bakarak satış işaretini günceller: ilk satış evrakı kanıt olarak yazılır ve
/// durum "bekliyor" olur. Kullanıcı kararı (onaylandi / reddedildi) korunur. Döner: şimdiki durum.
pub fn satis_isaretle<C: GenericClient>(c: &mut C, dosya: i64) -> Result<String, String> {
    let evraklar = c
        .query(
            "SELECT evrak_turu, aciklama, evrak_tarihi::date FROM evrak WHERE dosya_id = $1
              ORDER BY evrak_tarihi NULLS LAST, birim_evrak_no",
            &[&dosya],
        )
        .map_err(hata)?;
    let kanit = evraklar.iter().find(|s| satis_evraki_mi(&s.get::<_, String>(0), &s.get::<_, String>(1)));
    let durum: String = c.query_one("SELECT satis_durumu FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.get(0);
    if durum == "onaylandi" || durum == "reddedildi" {
        return Ok(durum);
    }
    match kanit {
        Some(k) => {
            let (tur, aciklama, gun): (String, String, Option<chrono::NaiveDate>) = (k.get(0), k.get(1), k.get(2));
            let metin: String = if aciklama.trim().is_empty() { tur } else { format!("{tur} ({})", aciklama.trim()) }.chars().take(300).collect();
            c.execute(
                "UPDATE dosya SET satis_durumu = 'bekliyor', satis_kanit = $2, satis_kanit_tarihi = $3 WHERE id = $1",
                &[&dosya, &metin, &gun],
            )
            .map_err(hata)?;
            Ok("bekliyor".into())
        }
        None => {
            c.execute("UPDATE dosya SET satis_durumu = '', satis_kanit = '', satis_kanit_tarihi = NULL WHERE id = $1", &[&dosya])
                .map_err(hata)?;
            Ok(String::new())
        }
    }
}

/// Kullanıcının satış kararı: `onay` true → satış başladı (onaylandi), false → reddedildi.
pub fn satis_karari<C: GenericClient>(c: &mut C, dosya: i64, onay: bool) -> Result<(), String> {
    let durum = if onay { "onaylandi" } else { "reddedildi" };
    let n = c
        .execute("UPDATE dosya SET satis_durumu = $2, satis_karar_zamani = now() WHERE id = $1", &[&dosya, &durum])
        .map_err(hata)?;
    if n == 0 {
        return Err("Dosya bulunamadı.".into());
    }
    Ok(())
}

/// Bağ türüne göre satışı kim yapar: bağlı dosyada alacaklı vekiliysek biz, diğer haciz / rehin alacaklısıysak başkası.
pub fn satisi_yapan(tur: &str) -> &'static str {
    match tur {
        "talimat" => "biz",
        "diger_haciz" | "rehin" => "baskasi",
        "iflas" => "iflas_idaresi",
        _ => "",
    }
}

// ── Bağlar ──────────────────────────────────────────────────────────────────────────────────────

/// Bağ adayları. `$1`: kapsam (None: bütün dosyalar; verilirse ana YA DA bağlı dosyası bunlardan olan çiftler).
/// Sütunlar: ana, bağlı, tür, müvekkil, borçlu, eşleşme. Çift başına en güçlü eşleşme (evrak > kimlik > ad).
const ADAY_SQL: &str = "
WITH acik AS (
    SELECT d.id, d.tur_kod, d.tur FROM dosya d WHERE d.yargi_turu = 2 AND d.durum_kod = 0
),
am AS (  -- ana dosya: bizim alacaklı müvekkillerimiz (talimat / iflas dosyası ana olmaz)
    SELECT x.dosya_id AS a, x.taraf_id AS m, t.ad_anahtari AS mk
      FROM dosya_taraf x JOIN taraf t ON t.id = x.taraf_id JOIN acik d ON d.id = x.dosya_id
     WHERE x.bizim_vekil AND x.rol = 'alacakli' AND x.uyapta_gorulmedi IS NULL
       AND d.tur_kod <> 1 AND d.tur NOT ILIKE '%iflas%'
),
bm AS (  -- bağlı dosya: temsil ettiğimiz taraf ve bağın türü
    SELECT x.dosya_id AS b, x.taraf_id AS m, t.ad_anahtari AS mk,
           CASE WHEN x.rol LIKE '%rehin%' OR x.rol LIKE '%ipotek%' THEN 'rehin'
                WHEN x.rol LIKE '%haciz%' THEN 'diger_haciz'
                WHEN x.rol = 'alacakli' AND d.tur_kod = 1 THEN 'talimat'
                WHEN x.rol = 'alacakli' AND d.tur ILIKE '%iflas%' THEN 'iflas' END AS tur
      FROM dosya_taraf x JOIN taraf t ON t.id = x.taraf_id JOIN acik d ON d.id = x.dosya_id
     WHERE x.bizim_vekil AND x.uyapta_gorulmedi IS NULL
),
mus AS (  -- müvekkili ortak çiftler (aynı taraf kaydı ya da aynı ad)
    SELECT am.a, bm.b, bm.tur, am.m FROM am JOIN bm ON bm.m = am.m
     WHERE bm.tur IS NOT NULL AND bm.b <> am.a AND ($1::bigint[] IS NULL OR am.a = ANY($1) OR bm.b = ANY($1))
    UNION
    SELECT am.a, bm.b, bm.tur, am.m FROM am JOIN bm ON am.mk <> '' AND bm.mk = am.mk
     WHERE bm.tur IS NOT NULL AND bm.b <> am.a AND ($1::bigint[] IS NULL OR am.a = ANY($1) OR bm.b = ANY($1))
),
bor AS (
    SELECT x.dosya_id AS d, x.taraf_id AS t, tr.ad_anahtari AS k,
           (tr.tckn IS NOT NULL OR tr.mersis_no IS NOT NULL OR tr.vergi_no <> '') AS kimlikli
      FROM dosya_taraf x JOIN taraf tr ON tr.id = x.taraf_id
     WHERE x.rol = 'borclu' AND x.uyapta_gorulmedi IS NULL
),
aday AS (
    SELECT mus.a, mus.b, mus.tur, mus.m, ab.t AS borclu,
           CASE WHEN ab.t = bb.t AND ab.kimlikli THEN 1 ELSE 2 END AS guc
      FROM mus JOIN bor ab ON ab.d = mus.a
      JOIN bor bb ON bb.d = mus.b AND (bb.t = ab.t OR (ab.k <> '' AND bb.k = ab.k))
    UNION ALL
    SELECT a.id, b.id, 'talimat', NULL::bigint, NULL::bigint, 0
      FROM dosya b JOIN dosya a ON a.id <> b.id AND a.yargi_turu = 2 AND a.durum_kod = 0 AND a.tur_kod <> 1
      JOIN birim ab ON ab.id = a.birim_id
     WHERE b.yargi_turu = 2 AND b.durum_kod = 0 AND b.tur_kod = 1 AND b.talimat_asil_birim <> '' AND b.talimat_asil_no <> ''
       AND lower(ab.ad) = lower(b.talimat_asil_birim)
       AND (a.dosya_no = b.talimat_asil_no OR a.dosya_no LIKE b.talimat_asil_no || ' %')
       AND ($1::bigint[] IS NULL OR a.id = ANY($1) OR b.id = ANY($1))
)
SELECT DISTINCT ON (a, b) a, b, tur, m, borclu,
       CASE guc WHEN 0 THEN 'evrak' WHEN 1 THEN 'kimlik' ELSE 'ad' END
  FROM aday ORDER BY a, b, guc, m NULLS LAST, borclu NULLS LAST";

/// Bağ hesabının özeti.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct BagOzet {
    /// Yeni eklenen bağ.
    pub eklenen: usize,
    /// Artık aday olmadığı için silinen (kullanıcı kararı olmayan) bağ.
    pub silinen: usize,
}

/// Verilen dosyaların (None: bütün) bağlarını yeniden hesaplar. Kullanıcının onayladığı / reddettiği bağ korunur;
/// kararsız bağlardan aday olmaktan çıkanlar silinir.
pub fn baglari_hesapla<C: GenericClient>(c: &mut C, dosyalar: Option<&[i64]>) -> Result<BagOzet, String> {
    let kapsam = dosyalar.map(<[i64]>::to_vec);
    let adaylar = c.query(ADAY_SQL, &[&kapsam]).map_err(hata)?;
    let mut tx = c.transaction().map_err(hata)?;
    let mut ozet = BagOzet::default();
    let (mut analar, mut baglilar) = (Vec::<i64>::new(), Vec::<i64>::new());
    for s in &adaylar {
        let (a, b, tur, m, borclu, eslesme): (i64, i64, String, Option<i64>, Option<i64>, String) =
            (s.get(0), s.get(1), s.get(2), s.get(3), s.get(4), s.get(5));
        let durum = if eslesme == "ad" { "bekliyor" } else { "otomatik" };
        let yeni: bool = tx
            .query_one(
                "INSERT INTO dosya_bag (ana_dosya_id, bagli_dosya_id, tur, muvekkil_taraf_id, borclu_taraf_id, eslesme, durum)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 ON CONFLICT ON CONSTRAINT uq_dosya_bag DO UPDATE SET
                     tur = EXCLUDED.tur, muvekkil_taraf_id = EXCLUDED.muvekkil_taraf_id,
                     borclu_taraf_id = EXCLUDED.borclu_taraf_id, eslesme = EXCLUDED.eslesme,
                     durum = CASE WHEN dosya_bag.durum IN ('onaylandi', 'reddedildi') THEN dosya_bag.durum ELSE EXCLUDED.durum END,
                     guncelleme = CASE WHEN (dosya_bag.tur, dosya_bag.eslesme, dosya_bag.durum)
                                            IS DISTINCT FROM (EXCLUDED.tur, EXCLUDED.eslesme, EXCLUDED.durum)
                                       THEN now() ELSE dosya_bag.guncelleme END
                 RETURNING (xmax = 0)",
                &[&a, &b, &tur, &m, &borclu, &eslesme, &durum],
            )
            .map_err(hata)?
            .get(0);
        if yeni {
            ozet.eklenen += 1;
        }
        analar.push(a);
        baglilar.push(b);
    }
    ozet.silinen = tx
        .execute(
            "DELETE FROM dosya_bag g
              WHERE g.durum IN ('otomatik', 'bekliyor')
                AND ($1::bigint[] IS NULL OR g.ana_dosya_id = ANY($1) OR g.bagli_dosya_id = ANY($1))
                AND NOT EXISTS (SELECT 1 FROM unnest($2::bigint[], $3::bigint[]) AS y(a, b)
                                 WHERE y.a = g.ana_dosya_id AND y.b = g.bagli_dosya_id)",
            &[&kapsam, &analar, &baglilar],
        )
        .map_err(hata)? as usize;
    tx.commit().map_err(hata)?;
    Ok(ozet)
}

/// Bir dosyanın tarafları yazıldıktan sonra: rol işaretleri ve bağları (yalnız o dosya için).
pub fn dosya_guncelle<C: GenericClient>(c: &mut C, dosya: i64) -> Result<BagOzet, String> {
    rolleri_isaretle(c, Some(&[dosya]))?;
    baglari_hesapla(c, Some(&[dosya]))
}

/// Bütün dosyalarda rol işaretleri ve bağlar (avukat listesi değişince, ilk kurulumda). Yalnız yerel veri.
pub fn hepsini_guncelle<C: GenericClient>(c: &mut C) -> Result<BagOzet, String> {
    rolleri_isaretle(c, None)?;
    baglari_hesapla(c, None)
}

/// Bu sürümün geri doldurması yapıldı mı (`buro_ayar`)? Yapılmadıysa bütün dosyalar için bir kez çalıştırır.
pub const GERI_DOLDURMA_AYARI: &str = "dosya_bag_geri_doldurma";

pub fn gerekirse_geri_doldur<C: GenericClient>(c: &mut C) -> Result<Option<BagOzet>, String> {
    let yapildi = c
        .query_opt("SELECT 1 FROM buro_ayar WHERE anahtar = $1", &[&GERI_DOLDURMA_AYARI])
        .map_err(hata)?
        .is_some();
    if yapildi {
        return Ok(None);
    }
    let ozet = hepsini_guncelle(c)?;
    c.execute(
        "INSERT INTO buro_ayar (anahtar, deger) VALUES ($1, $2)
         ON CONFLICT (anahtar) DO UPDATE SET deger = EXCLUDED.deger, guncellendi = now()",
        &[&GERI_DOLDURMA_AYARI, &json!({"eklenen": ozet.eklenen})],
    )
    .map_err(hata)?;
    Ok(Some(ozet))
}

/// Kullanıcının kararı: `onay` true → onaylandı, false → reddedildi.
pub fn bag_karari<C: GenericClient>(c: &mut C, id: i64, onay: bool, kim: &str) -> Result<(), String> {
    let durum = if onay { "onaylandi" } else { "reddedildi" };
    let n = c
        .execute(
            "UPDATE dosya_bag SET durum = $2, onaylayan = $3, onay_zamani = now(), guncelleme = now() WHERE id = $1",
            &[&id, &durum, &kim],
        )
        .map_err(hata)?;
    if n == 0 {
        return Err("Bağ bulunamadı.".into());
    }
    Ok(())
}

/// Bağ onayı ekranı (`GET baglar?durum=`): bağlar ve durum sayıları. `durum`: bekliyor | gecerli (otomatik +
/// onaylandı) | reddedildi | "" (hepsi). `dosya` verilirse yalnız o dosyanın bağları (ana ya da bağlı).
pub fn bag_listesi<C: GenericClient>(c: &mut C, durum: &str, dosya: Option<i64>) -> Result<Value, String> {
    let durumlar: Vec<String> = match durum {
        "bekliyor" => vec!["bekliyor".into()],
        "gecerli" => vec!["otomatik".into(), "onaylandi".into()],
        "reddedildi" => vec!["reddedildi".into()],
        "" | "hepsi" => vec!["bekliyor".into(), "otomatik".into(), "onaylandi".into(), "reddedildi".into()],
        _ => return Err("Durum geçersiz.".into()),
    };
    let ad = |t: &str| crate::icra_api::ad_sql(t);
    let sql = format!(
        "SELECT g.id, g.tur, g.eslesme, g.durum, g.onaylayan, to_char(g.onay_zamani, 'DD.MM.YYYY HH24:MI'),
                a.id, ab.ad, a.dosya_no, a.durum_kod = 0, a.tur,
                b.id, bb.ad, b.dosya_no, b.durum_kod = 0, b.tur,
                COALESCE({bo}, ''), COALESCE({mu}, ''),
                ARRAY(SELECT {xa} FROM dosya_taraf y JOIN taraf xa ON xa.id = y.taraf_id
                       WHERE y.dosya_id = b.id AND y.bizim_vekil AND y.uyapta_gorulmedi IS NULL ORDER BY y.sira, y.id),
                ARRAY(SELECT y.rol FROM dosya_taraf y WHERE y.dosya_id = b.id AND y.bizim_vekil AND y.uyapta_gorulmedi IS NULL
                       ORDER BY y.sira, y.id),
                b.satis_durumu, b.satis_kanit, to_char(b.satis_kanit_tarihi, 'DD.MM.YYYY')
           FROM dosya_bag g
           JOIN dosya a ON a.id = g.ana_dosya_id JOIN birim ab ON ab.id = a.birim_id
           JOIN dosya b ON b.id = g.bagli_dosya_id JOIN birim bb ON bb.id = b.birim_id
           LEFT JOIN taraf tb ON tb.id = g.borclu_taraf_id
           LEFT JOIN taraf tm ON tm.id = g.muvekkil_taraf_id
          WHERE g.durum = ANY($1) AND ($2::bigint IS NULL OR g.ana_dosya_id = $2 OR g.bagli_dosya_id = $2)
          ORDER BY (g.durum = 'bekliyor') DESC, ab.ad, a.yil, a.sira_no, bb.ad, b.yil, b.sira_no
          LIMIT 3000",
        bo = ad("tb"),
        mu = ad("tm"),
        xa = ad("xa"),
    );
    let satirlar: Vec<Value> = c
        .query(&sql, &[&durumlar, &dosya])
        .map_err(hata)?
        .iter()
        .map(|s| {
            json!({
                "id": s.get::<_, i64>(0), "tur": s.get::<_, String>(1), "eslesme": s.get::<_, String>(2),
                "durum": s.get::<_, String>(3), "onaylayan": s.get::<_, String>(4), "onay_zamani": s.get::<_, Option<String>>(5),
                "ana": {"id": s.get::<_, i64>(6), "birim": s.get::<_, String>(7), "dosya_no": s.get::<_, String>(8),
                        "acik": s.get::<_, bool>(9), "tur": s.get::<_, String>(10)},
                "bagli": {"id": s.get::<_, i64>(11), "birim": s.get::<_, String>(12), "dosya_no": s.get::<_, String>(13),
                          "acik": s.get::<_, bool>(14), "tur": s.get::<_, String>(15),
                          "bizim_taraflar": s.get::<_, Vec<String>>(18), "bizim_roller": s.get::<_, Vec<String>>(19),
                          "satis_durumu": s.get::<_, String>(20), "satis_kanit": s.get::<_, String>(21),
                          "satis_kanit_tarihi": s.get::<_, Option<String>>(22)},
                "satisi_yapan": satisi_yapan(&s.get::<_, String>(1)),
                "borclu": s.get::<_, String>(16), "muvekkil": s.get::<_, String>(17),
            })
        })
        .collect();
    let mut sayilar = json!({"bekliyor": 0, "gecerli": 0, "reddedildi": 0});
    for s in c
        .query(
            "SELECT CASE WHEN durum IN ('otomatik', 'onaylandi') THEN 'gecerli' ELSE durum END, count(*) FROM dosya_bag
              WHERE $1::bigint IS NULL OR ana_dosya_id = $1 OR bagli_dosya_id = $1 GROUP BY 1",
            &[&dosya],
        )
        .map_err(hata)?
    {
        sayilar[s.get::<_, String>(0)] = json!(s.get::<_, i64>(1));
    }
    Ok(json!({"satirlar": satirlar, "sayilar": sayilar}))
}

/// Bağ sayıları: (tür, durum) → adet (rapor ve sınama için).
pub fn bag_sayilari<C: GenericClient>(c: &mut C) -> Result<HashMap<(String, String), i64>, String> {
    Ok(c.query("SELECT tur, durum, count(*) FROM dosya_bag GROUP BY tur, durum", &[])
        .map_err(hata)?
        .iter()
        .map(|s| ((s.get(0), s.get(1)), s.get(2)))
        .collect())
}

/// Gerçek veritabanı üzerinde senaryo; `veritabani::tests::uctan_uca` içinden çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use crate::icra_kayit as kayit;
    use crate::icra_veri::{dosya_kunyesi_kaydet, YargiTuru};
    let sessiz = |_: &str| {};
    let icra = Some(YargiTuru::Icra.kod());
    let mut dosya = |no: &str, acik: bool, tur_kod: i64, tur: &str, birim: &str, bid: i64| -> i64 {
        let (durum_kod, durum) = if acik { (0, "Açık") } else { (1, "Kapalı (Haricen Tahsil - 01.11.2026)") };
        let rec = json!({"dosyaId": "x", "dosyaNo": no, "dosyaDurumKod": durum_kod, "dosyaDurum": durum, "dosyaTurKod": tur_kod,
                         "dosyaTur": tur, "birimAdi": birim, "birimId": bid, "dosyaAcilisTarihi": "01.06.2026"});
        dosya_kunyesi_kaydet(c, &rec, icra).unwrap().0
    };
    let a = dosya("2026/101", true, 35, "İcra Dosyası", "Bağ 1. İcra Dairesi", 97001);
    let satis = dosya("2025/50", true, 35, "İcra Dosyası", "Bağ Gayrimenkul Satış İcra Dairesi", 97002);
    let talimat = dosya("2026/7", true, 1, "Talimat Dosyası", "Bağ 2. İcra Dairesi", 97003);
    let rehin = dosya("2026/8", true, 35, "İcra Dosyası", "Bağ 3. İcra Dairesi", 97004);
    let kapali = dosya("2024/9", false, 35, "İcra Dosyası", "Bağ 4. İcra Dairesi", 97005);
    let baska = dosya("2026/10", true, 35, "İcra Dosyası", "Bağ 5. İcra Dairesi", 97006);
    let evrakli = dosya("2026/11", true, 1, "Talimat Dosyası", "Bağ 6. İcra Dairesi", 97007);
    drop(dosya);

    let biz = "[BAĞ AVUKAT, DİĞER AVUKAT]";
    let muv = |rol: &str| json!({"adi": "ZETA FAKTORİNG A.Ş.", "rol": rol, "kisiKurum": "Kurum", "vekil": biz});
    let borclu = |ad: &str| json!({"adi": ad, "rol": "Borçlu", "kisiKurum": "Kişi"});
    let kimlik = |c: &mut postgres::Client, d: i64, ad: &str, soyad: &str| {
        kayit::borclu_kimliklerini_kaydet(c, d, &[json!({"kisiTumDVO": {"adi": ad, "soyadi": soyad, "tcKimlikNo": "11111111110"}})], &sessiz)
            .unwrap();
    };
    kayit::dosya_taraf_kaydet(c, a, &[muv("Alacaklı"), borclu("ALİ VELİOĞLU")], &sessiz).unwrap();
    kimlik(c, a, "ALİ", "VELİOĞLU");
    kayit::dosya_taraf_kaydet(
        c,
        satis,
        &[json!({"adi": "OMEGA BANK A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum", "vekil": "[BAŞKA AVUKAT]"}),
          muv("Diğer Haciz Alacaklısı"), borclu("ALİ VELİOĞLU")],
        &sessiz,
    )
    .unwrap();
    kimlik(c, satis, "ALİ", "VELİOĞLU");
    // Talimatta borçlu kimliksiz: yalnız adla eşleşir → onay bekler.
    kayit::dosya_taraf_kaydet(c, talimat, &[muv("Alacaklı"), borclu("Ali  Velioğlu")], &sessiz).unwrap();
    kayit::dosya_taraf_kaydet(c, rehin, &[muv("Rehin Alacaklısı"), borclu("AYŞE BAŞKA")], &sessiz).unwrap();
    kayit::dosya_taraf_kaydet(c, kapali, &[muv("Diğer Haciz Alacaklısı"), borclu("ALİ VELİOĞLU")], &sessiz).unwrap();
    kimlik(c, kapali, "ALİ", "VELİOĞLU");
    kayit::dosya_taraf_kaydet(
        c,
        baska,
        &[json!({"adi": "BAŞKA MÜVEKKİL LTD. ŞTİ.", "rol": "Diğer Haciz Alacaklısı", "kisiKurum": "Kurum", "vekil": biz}),
          borclu("ALİ VELİOĞLU")],
        &sessiz,
    )
    .unwrap();
    kimlik(c, baska, "ALİ", "VELİOĞLU");
    // Evraklı talimat: taraflar bizimle ilgisiz ama talimat gönderme yazısı doğrudan ana dosyayı gösteriyor.
    kayit::dosya_taraf_kaydet(c, evrakli, &[json!({"adi": "KAPPA A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"}), borclu("VELİ KAPPA")], &sessiz)
        .unwrap();
    let evrak = json!({"tumEvraklar": {"2026/11(Talimat Dosyası)": [
        {"birimEvrakNo": 5, "tur": TALIMAT_YAZISI, "gonderenYerKisi": "Bağ 1. İcra Dairesi", "gonderenDosyaNo": "2026/101"}]}});
    assert!(talimat_asil_yaz(c, evrakli, &evrak).unwrap().is_some());

    crate::icra_dosyalar::avukat_ekle(c, "BAĞ AVUKAT").unwrap();
    hepsini_guncelle(c).unwrap();

    let bizim: bool = c
        .query_one(
            "SELECT bool_and(x.bizim_vekil) FROM dosya_taraf x WHERE x.dosya_id = $1 AND x.rol = 'alacakli'",
            &[&a],
        )
        .unwrap()
        .get(0);
    assert!(bizim, "ana dosyada müvekkilimiz işaretli");
    let omega: bool = c
        .query_one("SELECT x.bizim_vekil FROM dosya_taraf x WHERE x.dosya_id = $1 AND x.rol = 'alacakli'", &[&satis])
        .unwrap()
        .get(0);
    assert!(!omega, "başka avukatın tarafı işaretlenmez");

    let baglar = |c: &mut postgres::Client| -> Vec<(i64, String, String, String)> {
        c.query(
            "SELECT bagli_dosya_id, tur, eslesme, durum FROM dosya_bag WHERE ana_dosya_id = $1 ORDER BY bagli_dosya_id",
            &[&a],
        )
        .unwrap()
        .iter()
        .map(|s| (s.get(0), s.get(1), s.get(2), s.get(3)))
        .collect()
    };
    let bek = |d: i64, tur: &str, es: &str, du: &str| (d, tur.to_string(), es.to_string(), du.to_string());
    let mut beklenen = vec![
        bek(satis, "diger_haciz", "kimlik", "otomatik"),
        bek(talimat, "talimat", "ad", "bekliyor"),
        bek(evrakli, "talimat", "evrak", "otomatik"),
    ];
    beklenen.sort();
    assert_eq!(baglar(c), beklenen, "rehin (borçlu farklı), kapalı ve başka müvekkil bağlanmaz");
    let ters: i64 = c
        .query_one("SELECT count(*) FROM dosya_bag WHERE bagli_dosya_id = $1 OR ana_dosya_id IN ($2, $3, $4)", &[&a, &satis, &talimat, &evrakli])
        .unwrap()
        .get(0);
    assert_eq!(ters, 0, "talimat / satış dosyası ana olmaz");

    // Kullanıcı adla eşleşen bağı reddeder: yeniden hesaplamada geri gelmez.
    let id: i64 = c.query_one("SELECT id FROM dosya_bag WHERE ana_dosya_id = $1 AND bagli_dosya_id = $2", &[&a, &talimat]).unwrap().get(0);
    bag_karari(c, id, false, "test").unwrap();
    assert_eq!(hepsini_guncelle(c).unwrap(), BagOzet::default());
    assert_eq!(baglar(c)[1..2], [bek(talimat, "talimat", "ad", "reddedildi")][..]);
    // Onay ekranı listesi: durum süzgeci ve sayılar.
    let l = bag_listesi(c, "gecerli", Some(a)).unwrap();
    assert_eq!(l["sayilar"], json!({"bekliyor": 0, "gecerli": 2, "reddedildi": 1}));
    assert_eq!(l["satirlar"].as_array().unwrap().len(), 2);
    let s = &l["satirlar"].as_array().unwrap().iter().find(|s| s["bagli"]["id"] == satis).unwrap().clone();
    assert_eq!((s["borclu"].as_str(), s["muvekkil"].as_str(), s["ana"]["dosya_no"].as_str()), (Some("ALİ VELİOĞLU"), Some("ZETA FAKTORİNG A.Ş."), Some("2026/101")));
    assert_eq!(s["bagli"]["bizim_roller"], json!(["diger haciz alacaklisi"]));
    assert!(bag_listesi(c, "yanlis", None).is_err());
    assert_eq!(s["satisi_yapan"], "baskasi", "diğer haciz alacaklısıysak satışı başkası yapar");

    // Evrak listesi gerekli: bağlı dosya adayı (diğer haciz alacaklısıyız) hiç okunmadı → evet; evraklı talimat → hayır.
    let gerekli = |c: &mut postgres::Client, d: i64| -> bool {
        c.query_opt(&format!("SELECT 1 FROM dosya d WHERE d.id = $1 AND {}", evrak_gerekli_sql("d")), &[&d]).unwrap().is_some()
    };
    assert!(gerekli(c, satis));
    assert!(!gerekli(c, evrakli), "asıl dosyası okunmuş, bizim rolümüz yok");
    assert!(!gerekli(c, a), "takip dosyamızda evrak listesi bağ için istenmez");
    // Satış evrakı → onaya sunulur; kullanıcı kararı yeni evrakla değişmez.
    kayit::evrak_listesi_kaydet(c, satis, &[json!({"birimEvrakNo": 1, "tur": "Haciz Müzekkeresi", "onaylandigiTarih": "01/06/2026"}),
                                           json!({"birimEvrakNo": 7, "tur": "Kıymet Takdiri Raporu", "onaylandigiTarih": "12/09/2026"})])
        .unwrap();
    assert!(!gerekli(c, satis), "evrak listesi yeni okundu");
    let sd = |c: &mut postgres::Client| -> (String, String) {
        let r = c.query_one("SELECT satis_durumu, satis_kanit FROM dosya WHERE id = $1", &[&satis]).unwrap();
        (r.get(0), r.get(1))
    };
    assert_eq!(sd(c), ("bekliyor".to_string(), "Kıymet Takdiri Raporu".to_string()));
    let l = bag_listesi(c, "gecerli", Some(a)).unwrap();
    let s = l["satirlar"].as_array().unwrap().iter().find(|s| s["bagli"]["id"] == satis).unwrap().clone();
    assert_eq!((s["bagli"]["satis_durumu"].as_str(), s["bagli"]["satis_kanit_tarihi"].as_str()), (Some("bekliyor"), Some("12.09.2026")));
    satis_karari(c, satis, true).unwrap();
    kayit::evrak_listesi_kaydet(c, satis, &[json!({"birimEvrakNo": 9, "tur": "Satış İlanı", "onaylandigiTarih": "01/10/2026"})]).unwrap();
    assert_eq!(sd(c).0, "onaylandi");
    // Satış evrakı olmayan dosyada işaret yok.
    kayit::evrak_listesi_kaydet(c, rehin, &[json!({"birimEvrakNo": 1, "tur": "Tensip Zaptı", "onaylandigiTarih": "01/06/2026"})]).unwrap();
    let r: String = c.query_one("SELECT satis_durumu FROM dosya WHERE id = $1", &[&rehin]).unwrap().get(0);
    assert_eq!(r, "");

    // Satış dosyası kapandı: bağı düşer (yalnız o dosya güncellenince de).
    c.execute("UPDATE dosya SET durum_kod = 1 WHERE id = $1", &[&satis]).unwrap();
    let o = dosya_guncelle(c, satis).unwrap();
    assert_eq!(o.silinen, 1);
    assert!(baglar(c).iter().all(|b| b.0 != satis));

    // Avukat listesinden çıkınca işaret düşer.
    c.execute("UPDATE buro_ayar SET deger = '{\"adlar\": []}' WHERE anahtar = $1", &[&crate::icra_dosyalar::AVUKAT_AYARI]).unwrap();
    rolleri_isaretle(c, Some(&[a])).unwrap();
    let bizim: bool = c
        .query_one("SELECT bool_or(x.bizim_vekil) FROM dosya_taraf x WHERE x.dosya_id = $1", &[&a])
        .unwrap()
        .get(0);
    assert!(!bizim);

    // Geri doldurma bir kez yapılır (açılıştaki arka plan işi işareti koymuş olabilir; silinip sınanır).
    c.execute("DELETE FROM buro_ayar WHERE anahtar = $1", &[&GERI_DOLDURMA_AYARI]).unwrap();
    assert!(gerekirse_geri_doldur(c).unwrap().is_some());
    assert!(gerekirse_geri_doldur(c).unwrap().is_none());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn satis_evraki_taninir() {
        assert!(satis_evraki_mi("Kıymet Takdiri Raporu", ""));
        assert!(satis_evraki_mi("SATIŞ TALEBİ", ""));
        assert!(satis_evraki_mi("Diğer", "Satış ilanı yayımlandı"));
        assert!(satis_evraki_mi("İhale Tutanağı", ""));
        assert!(!satis_evraki_mi("Haciz Müzekkeresi", ""));
        assert!(!satis_evraki_mi("Tensip Zaptı", ""));
        assert_eq!(satisi_yapan("talimat"), "biz");
        assert_eq!(satisi_yapan("diger_haciz"), "baskasi");
        assert_eq!(satisi_yapan("rehin"), "baskasi");
    }

    #[test]
    fn talimat_yazisi_duz_listeden_de_cozulur() {
        let v = json!([{"birimEvrakNo": 2, "tur": "İcra Dairesi Talimat Gönderme Yazısı", "gonderenYerKisi": "İzmir 2. İcra Dairesi", "gonderenDosyaNo": "2019/9002"}]);
        assert_eq!(talimat_asil_coz(&v), Some(("İzmir 2. İcra Dairesi".into(), "2019/9002".into())));
    }

    #[test]
    fn talimat_yazisi_cozulur() {
        let v = json!({"tumEvraklar": {"2024/9010(Talimat Dosyası)": [
            {"birimEvrakNo": 843093, "tur": "Reddiyat Banka Ödeme Dekontu", "gonderenYerKisi": "Adana 1. Genel İcra Dairesi", "gonderenDosyaNo": "2024/9010"},
            {"birimEvrakNo": 663660, "tur": "Talimat Cevap Yazısı", "gonderenYerKisi": "Adana 1. Genel İcra Dairesi", "gonderenDosyaNo": "2024/9010"},
            {"birimEvrakNo": 660001, "tur": "İcra Dairesi Talimat Gönderme Yazısı", "gonderenYerKisi": "İzmir 2. İcra Dairesi", "gonderenDosyaNo": "2019/9002"}
        ]}});
        assert_eq!(talimat_asil_coz(&v), Some(("İzmir 2. İcra Dairesi".into(), "2019/9002".into())));
        assert_eq!(talimat_asil_coz(&json!({"tumEvraklar": {}})), None);
        assert_eq!(talimat_asil_coz(&json!("<root/>")), None);
        // Dosya no yoksa sayı alanı kullanılır; en eski yazı seçilir.
        let v = json!({"tumEvraklar": {"x": [
            {"birimEvrakNo": 9, "tur": "İcra Dairesi Talimat Gönderme Yazısı", "gonderenYerKisi": "B", "gonderenDosyaNo": "2020/2"},
            {"birimEvrakNo": 3, "tur": "İCRA DAİRESİ TALİMAT GÖNDERME YAZISI", "gonderenYerKisi": "A", "gonderenSayi": "2020/1"}
        ]}});
        assert_eq!(talimat_asil_coz(&v), Some(("A".into(), "2020/1".into())));
    }
}
