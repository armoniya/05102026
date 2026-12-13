//! Güncelleme kaydı ve değişiklikleri (1.12.2026, kullanıcı isteği: "her güncellemede o güncellemenin değişiklikleri
//! verilsin"; Dosya Listesi, Tebligatlar, Kesinleştirme, Sorgu).
//!
//! UYAP'tan alan her iş (`icra_guncelle::calistir`) başlarken `guncelleme_kaydi`na bir satır açar ve bittiğinde
//! durumunu, bitiş mesajını ve raporunu yazar. İş sürerken yazılan durum olayları (`durum_olayi`) o satıra bağlanır:
//! işin veritabanı kapısı (`icra_guncelle::vt`) kapanış boyunca `icra_veri::guncelleme_icinde` kurar, olay yazıcısı
//! kimliği oradan alır. Böylece eşzamanlı başka iş ya da elle düzeltme yanlış güncellemeye bağlanmaz.
//!
//! Değişiklik türleri (`icra_veri::OlayTur`): dosya durumu (açık → kapalı), yeni dosya, UYAP listesinde bulunamadı,
//! taraf eklendi / görülmedi / yeniden görüldü / kimliğiyle ayrıldı, yeni tebligat, tebligat durumu (PTT), UYAP'ta
//! kesinleşme, kesinleştirme talebi, sorgu sonucu ve hesaplanan kesinleşme / tebliğ / takip aşaması.
//!
//! Uçlar (`/__cu__/veri/…`, `icra_api::dagit`; UYAP'a istek atılmaz):
//!   GET guncellemeler?tur=liste,hepsi&adet=10 — son güncellemeler ve değişiklik sayıları
//!   GET guncelleme?id=N                       — kayıt, özet ve değişiklik satırları (dosya künyesiyle)

use postgres::GenericClient;
use serde_json::{json, Value};

use crate::icra_veri::{durum_olayi_yaz, OlayKaynak, OlayTur, YeniOlay};

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

/// Ayrıntıda en çok bu kadar değişiklik satırı döner (bütün açık dosyaların ilk taraf alımı gibi büyük işlerde).
const EN_COK_SATIR: i64 = 5000;

/// İşin güncelleme kaydını açar. Döner: kayıt kimliği.
pub fn kayit_ac<C: GenericClient>(c: &mut C, tur: &str, kapsam: &str) -> Result<i64, String> {
    kayit_ac_kim(c, tur, kapsam, "", None)
}

/// İşin güncelleme kaydını işi başlatan hesapla açar (Günlük İş Raporu "Programdaki UYAP işleri", şema 0050).
/// `hesap` boş: kendiliğinden çalışan iş (kişi raporuna girmez). `dosya`: tek dosya işinin dosyası.
pub fn kayit_ac_kim<C: GenericClient>(c: &mut C, tur: &str, kapsam: &str, hesap: &str, dosya: Option<i64>) -> Result<i64, String> {
    let hesap: String = hesap.trim().chars().take(200).collect();
    Ok(c.query_one(
        "INSERT INTO guncelleme_kaydi (tur, kapsam, hesap, dosya_id) VALUES ($1, $2, $3, (SELECT id FROM dosya WHERE id = $4)) RETURNING id",
        &[&tur, &kapsam, &hesap, &dosya],
    )
    .map_err(hata)?
    .get(0))
}

/// İşin kapsadığı dosya sayısı (iş bitince).
pub fn kayit_dosya_sayisi<C: GenericClient>(c: &mut C, id: i64, sayi: i32) -> Result<(), String> {
    c.execute("UPDATE guncelleme_kaydi SET dosya_sayisi = $2 WHERE id = $1", &[&id, &sayi]).map_err(hata)?;
    Ok(())
}

/// İş bitince: durum (bitti | iptal | hata), bitiş mesajı ve rapor satırları. Döner: değişiklik özeti.
pub fn kayit_kapat<C: GenericClient>(c: &mut C, id: i64, durum: &str, mesaj: &str, rapor: &[String]) -> Result<Value, String> {
    c.execute(
        "UPDATE guncelleme_kaydi SET bitis = now(), durum = $2, mesaj = $3, rapor = $4 WHERE id = $1",
        &[&id, &durum, &mesaj, &json!(rapor)],
    )
    .map_err(hata)?;
    ozet(c, id)
}

/// Değişiklik özeti: {olay, dosya, turler: [{tur, etiket, adet, dosya}]} (adede göre çoktan aza).
pub fn ozet<C: GenericClient>(c: &mut C, id: i64) -> Result<Value, String> {
    let satirlar = c
        .query(
            "SELECT tur, count(*), count(DISTINCT dosya_id) FROM durum_olayi WHERE guncelleme_id = $1
              GROUP BY tur ORDER BY count(*) DESC, tur",
            &[&id],
        )
        .map_err(hata)?;
    let toplam: i64 = satirlar.iter().map(|s| s.get::<_, i64>(1)).sum();
    let dosya: i64 = c
        .query_one("SELECT count(DISTINCT dosya_id) FROM durum_olayi WHERE guncelleme_id = $1", &[&id])
        .map_err(hata)?
        .get(0);
    let turler: Vec<Value> = satirlar
        .iter()
        .map(|s| {
            let tur: String = s.get(0);
            json!({"tur": tur, "etiket": OlayTur::etiket_bul(&tur), "adet": s.get::<_, i64>(1), "dosya": s.get::<_, i64>(2)})
        })
        .collect();
    Ok(json!({"olay": toplam, "dosya": dosya, "turler": turler}))
}

/// Son güncellemeler (yeniden eskiye). `turler` boşsa hepsi.
pub fn guncellemeler<C: GenericClient>(c: &mut C, turler: &[String], adet: i64) -> Result<Value, String> {
    let satirlar = c
        .query(
            "SELECT g.id, g.tur, g.kapsam, to_char(g.baslangic, 'YYYY-MM-DD HH24:MI'), to_char(g.bitis, 'YYYY-MM-DD HH24:MI'),
                    g.durum, g.mesaj,
                    (SELECT count(*) FROM durum_olayi o WHERE o.guncelleme_id = g.id),
                    (SELECT count(DISTINCT o.dosya_id) FROM durum_olayi o WHERE o.guncelleme_id = g.id)
               FROM guncelleme_kaydi g
              WHERE cardinality($1::text[]) = 0 OR g.tur = ANY($1)
              ORDER BY g.baslangic DESC, g.id DESC LIMIT $2",
            &[&turler, &adet.clamp(1, 100)],
        )
        .map_err(hata)?;
    Ok(Value::Array(
        satirlar
            .iter()
            .map(|s| {
                json!({
                    "id": s.get::<_, i64>(0), "tur": s.get::<_, String>(1), "kapsam": s.get::<_, String>(2),
                    "baslangic": s.get::<_, Option<String>>(3), "bitis": s.get::<_, Option<String>>(4),
                    "durum": s.get::<_, String>(5), "mesaj": s.get::<_, String>(6),
                    "olay": s.get::<_, i64>(7), "dosya": s.get::<_, i64>(8),
                })
            })
            .collect(),
    ))
}

/// Güncellemenin kaydı, özeti ve değişiklik satırları.
pub fn ayrinti<C: GenericClient>(c: &mut C, id: i64) -> Result<Option<Value>, String> {
    let Some(k) = c
        .query_opt(
            "SELECT tur, kapsam, to_char(baslangic, 'YYYY-MM-DD HH24:MI'), to_char(bitis, 'YYYY-MM-DD HH24:MI'), durum, mesaj, rapor
               FROM guncelleme_kaydi WHERE id = $1",
            &[&id],
        )
        .map_err(hata)?
    else {
        return Ok(None);
    };
    let satirlar = c
        .query(
            "SELECT o.id, o.dosya_id, b.ad, d.dosya_no, d.durum, o.taraf_adi, o.tur, o.eski, o.yeni, o.aciklama,
                    to_char(o.zaman, 'YYYY-MM-DD HH24:MI')
               FROM durum_olayi o JOIN dosya d ON d.id = o.dosya_id JOIN birim b ON b.id = d.birim_id
              WHERE o.guncelleme_id = $1
              ORDER BY b.ad, d.yil, d.sira_no, o.id
              LIMIT $2",
            &[&id, &EN_COK_SATIR],
        )
        .map_err(hata)?;
    let olaylar: Vec<Value> = satirlar
        .iter()
        .map(|s| {
            let tur: String = s.get(6);
            json!({
                "id": s.get::<_, i64>(0), "dosya": s.get::<_, i64>(1), "birim": s.get::<_, String>(2),
                "dosya_no": s.get::<_, String>(3), "dosya_durumu": s.get::<_, String>(4), "taraf": s.get::<_, String>(5),
                "tur": tur, "tur_etiket": OlayTur::etiket_bul(&tur), "eski": s.get::<_, String>(7), "yeni": s.get::<_, String>(8),
                "aciklama": s.get::<_, String>(9), "zaman": s.get::<_, Option<String>>(10),
            })
        })
        .collect();
    let ozet = ozet(c, id)?;
    let kesik = ozet["olay"].as_i64().unwrap_or(0) > EN_COK_SATIR;
    Ok(Some(json!({
        "id": id, "tur": k.get::<_, String>(0), "kapsam": k.get::<_, String>(1),
        "baslangic": k.get::<_, Option<String>>(2), "bitis": k.get::<_, Option<String>>(3),
        "durum": k.get::<_, String>(4), "mesaj": k.get::<_, String>(5), "rapor": k.get::<_, Value>(6),
        "ozet": ozet, "olaylar": olaylar, "kesik": kesik,
    })))
}

/// Satırları güncellemede değişen dosyalarla süzer (güncelleme seçilmemişse dokunmaz; Dosya Listesi süzgeci).
pub fn suz<C: GenericClient, T>(mut satirlar: Vec<T>, c: &mut C, guncelleme: Option<i64>, dosya: impl Fn(&T) -> i64) -> Result<Vec<T>, String> {
    if let Some(g) = guncelleme {
        let degisen: std::collections::HashSet<i64> = c
            .query("SELECT DISTINCT dosya_id FROM durum_olayi WHERE guncelleme_id = $1", &[&g])
            .map_err(hata)?
            .iter()
            .map(|s| s.get(0))
            .collect();
        satirlar.retain(|s| degisen.contains(&dosya(s)));
    }
    Ok(satirlar)
}

/// Değişiklik satırında tebligatın adı: tür ve barkod (e-tebligatta "E-tebligat").
pub fn tebligat_adi(tur: &str, barkod: &str, elektronik: bool) -> String {
    let tur = if tur.trim().is_empty() { "Tebligat" } else { tur.trim() };
    match (elektronik, barkod.trim()) {
        (true, _) => format!("{tur} · E-tebligat"),
        (false, "") => tur.to_string(),
        (false, b) => format!("{tur} · Barkod {b}"),
    }
}

/// PTT durumunun görünen metni (boşsa henüz sorgulanmadı).
pub fn ptt_metni(durum: &str, elektronik: bool) -> String {
    match durum.trim() {
        "" if elektronik => "E-tebligat".to_string(),
        "" => "PTT'de sorgulanmadı".to_string(),
        d => d.to_string(),
    }
}

/// UYAP'tan gelen bir farkı durum geçmişine yazar (kaynak UYAP; güncelleme kimliği iş parçacığından gelir).
pub fn yaz<C: GenericClient>(
    c: &mut C,
    dosya: i64,
    bag: Option<i64>,
    tur: OlayTur,
    eski: &str,
    yeni: &str,
    aciklama: &str,
) -> Result<(), String> {
    durum_olayi_yaz(
        c,
        &YeniOlay { dosya, dosya_taraf: bag, tur, eski, yeni, olay_tarihi: None, kaynak: OlayKaynak::Uyap, aciklama },
    )?;
    Ok(())
}
