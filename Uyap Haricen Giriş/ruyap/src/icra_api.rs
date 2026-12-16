//! Kendi ekranlarımız için büro veritabanı uçları (Aşama 7, veri katmanı).
//!
//! `/__cu__/veri/…` yolları bütün büro kullanıcılarına açıktır (bu bilgisayar, ofis ağı ve tünel);
//! veritabanı ofis bilgisayarındadır. Yalnız büro veritabanını okur / yazar; UYAP'a istek atmaz. Ekranlar (borçlu listesi, dosya penceresi, geçmiş, ayarlar) bu
//! uçlardan beslenir. Yanıt biçimi: `{"ok": true, "veri": …}` ya da `{"ok": false, "error": "…"}`.
//!
//!   GET  ozet                 sayılar ve takip aşamalarına göre dağılım
//!   GET  borclular            ?q=&asama=&durum=acik|kapali&birim=&alacakli=&borclu=&yil=&dosya_tur=&acilis_bas=&acilis_son=
//!                             &tur=&teblig=&mazbata=&kesinlesme=&sayfa=1&boyut=50 — borçlu başına satır (borçlusuz dosya
//!                             tek satır) + borçlunun bütün tebligatları + süzgeç seçenekleri (adetli)
//!   GET  dosya                ?id= — künye, takip türü, taraflar, tebligatlar, uygulanan süre
//!   GET  gecmis               ?dosya= — durum olayları (yeniden eskiye)
//!   GET  ptt                  ?tebligat= — PTT hareketleri
//!   GET  kurallar             kesinleşme süreleri (adlarıyla) + takip türü ağacı (UYAP listesi + dosyalarda görülenler,
//!                             dosya sayılarıyla) + veritabanındaki takip türü dağılımı
//!   POST kural / kural_sil    süre ekle, düzenle, sil (ardından bütün borçlular yeniden hesaplanır)
//!   POST kural_varsayilan     hazır kuralı varsayılan değerlerine döndür (hazır kurallar silinmez)
//!   GET  tatiller · POST tatil / tatil_sil
//!   POST itiraz               {bag, edildi, tarih} — elle itiraz
//!   POST kesinlesme_elle      {bag, durum} — "", konkordato, vefat, vasi, tehiri_icra
//!   POST islem_durumu         {dosya, durum, notu, bekleme_bitis}
//!   POST hesapla              {dosya?} — kesinleşme / tebliğ / takip aşamasını yeniden hesapla

use crate::icra_durum as durum;
use crate::icra_tebligatlar as teb_liste;
use crate::icra_dosyalar as dosya_liste;
use crate::icra_kesinlestirme as kesin;
use crate::icra_tebligat::{self as teb, tr_kucuk};
use crate::icra_veri::{
    self as veri, durum_olayi_yaz, IslemDurumu, KesinlesmeDurumu, OlayKaynak, OlayTur, Rol, TakipAsamasi, YeniOlay,
};
use chrono::NaiveDate;
use postgres::GenericClient;
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet, HashMap};

pub const ON_EK: &str = "__cu__/veri/";

pub fn is_path(path: &str) -> bool {
    path.trim_start_matches('/').starts_with(ON_EK)
}

fn hata(e: postgres::Error) -> String {
    format!("veritabanı: {e}")
}

fn gun(t: Option<NaiveDate>) -> Value {
    t.map(|t| json!(t.format("%Y-%m-%d").to_string())).unwrap_or(Value::Null)
}

fn gun_coz(v: &Value) -> Result<Option<NaiveDate>, String> {
    match v {
        Value::Null => Ok(None),
        Value::String(s) if s.trim().is_empty() => Ok(None),
        Value::String(s) => veri::tarih::gun_coz(s).map(Some).ok_or_else(|| format!("Tarih anlaşılamadı: {s}")),
        _ => Err("Tarih metin olmalı.".into()),
    }
}

/// Tarafın görünen adı (SQL): tüzelde unvan, gerçekte ad soyad; yoksa kimlik.
pub(crate) fn ad_sql(t: &str) -> String {
    format!(
        "CASE WHEN {t}.tur = 'tuzel'
              THEN COALESCE(NULLIF(btrim({t}.unvan), ''), {t}.mersis_no, NULLIF({t}.vergi_no, ''), 'Taraf #' || {t}.id)
              ELSE COALESCE(NULLIF(btrim({t}.ad || ' ' || {t}.soyad), ''), {t}.tckn, 'Taraf #' || {t}.id) END"
    )
}

/// UYAP'ın dosya kartını açmak için gereken künye (web arayüzü dosyayı UYAP'ta güncel kimliğiyle yeniden
/// bulup kartı açar; saklanan oturumluk `dosyaId` kullanılmaz).
#[allow(clippy::too_many_arguments)]
pub(crate) fn uyap_karti(birim_id: &str, birim_adi: &str, dosya_no: &str, tur_kod: i32, tur: &str, turu3: &str, durum: &str, durum_kod: i32) -> Value {
    json!({"birimId": birim_id, "birimAdi": birim_adi, "dosyaNo": dosya_no, "dosyaTurKod": tur_kod,
           "dosyaTurKodAciklama": tur, "birimTuru3": turu3, "dosyaDurum": durum, "dosyaDurumKod": durum_kod})
}

// ── Okuma ───────────────────────────────────────────────────────────────────────────────────────

/// Sayılar ve icra borçlularının takip aşamalarına göre dağılımı (aşama sırasıyla).
pub fn ozet<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let s = c
        .query_one(
            "SELECT (SELECT count(*) FROM dosya), (SELECT count(*) FROM dosya WHERE yargi_turu = 2),
                    (SELECT count(*) FROM dosya WHERE yargi_turu = 2 AND durum_kod = 0),
                    (SELECT count(*) FROM tebligat_barkod),
                    (SELECT to_char(max(son_senkron), 'YYYY-MM-DD HH24:MI') FROM dosya)",
            &[],
        )
        .map_err(hata)?;
    let mut sayilar: HashMap<String, i64> = HashMap::new();
    for r in c
        .query(
            "SELECT dt.takip_asamasi, count(*) FROM dosya_taraf dt JOIN dosya d ON d.id = dt.dosya_id
              WHERE dt.rol = 'borclu' AND d.yargi_turu = 2 GROUP BY dt.takip_asamasi",
            &[],
        )
        .map_err(hata)?
    {
        sayilar.insert(r.get(0), r.get(1));
    }
    let mut asamalar: Vec<Value> = TakipAsamasi::HEPSI
        .iter()
        .map(|a| json!({"kod": a.kod(), "etiket": a.etiket(), "adet": sayilar.get(a.kod()).copied().unwrap_or(0)}))
        .collect();
    if let Some(n) = sayilar.get("").filter(|n| **n > 0) {
        asamalar.push(json!({"kod": "", "etiket": "Henüz hesaplanmadı", "adet": n}));
    }
    // İcra daireleri (UYAP'tan güncelleme kapsamı için UYAP birim kimliğiyle).
    let birimler: Vec<Value> = c
        .query(
            "SELECT b.ad, b.birim_id, count(*) FILTER (WHERE d.durum_kod = 0) FROM dosya d JOIN birim b ON b.id = d.birim_id
              WHERE d.yargi_turu = 2 GROUP BY b.ad, b.birim_id ORDER BY b.ad",
            &[],
        )
        .map_err(hata)?
        .iter()
        .map(|r| json!({"ad": r.get::<_, String>(0), "birim_id": r.get::<_, String>(1), "acik": r.get::<_, i64>(2)}))
        .collect();
    Ok(json!({
        "birimler": birimler,
        "dosya": s.get::<_, i64>(0), "icra_dosya": s.get::<_, i64>(1), "acik_icra_dosya": s.get::<_, i64>(2),
        "tebligat": s.get::<_, i64>(3), "son_guncelleme": s.get::<_, Option<String>>(4),
        "borclu": sayilar.values().sum::<i64>(), "asamalar": asamalar,
    }))
}

#[derive(Debug, Default, Clone)]
pub struct Filtre {
    /// Dosya no, birim, borçlu ya da alacaklı adında aranır (Türkçe-duyarsız).
    pub q: String,
    /// Takip aşaması kodu; boş = hepsi.
    pub asama: String,
    /// Dosya listesi (`icra_listeler`): yalnız bu listedeki dosyalar; None = hepsi.
    pub liste: Option<i64>,
    /// Dosyanın UYAP durumu: "acik" | "kapali" | "" (hepsi).
    pub durum: String,
    /// İcra dairesi. Düz metin: içinde geçen; `=` ile başlarsa tam eşleşme (listeden seçilen); `!` ile başlarsa
    /// listedekiler HARİÇ hepsi ("Tümünü seç" sonra bazılarını kaldır; `!` tek başına: hepsi).
    pub birim: String,
    /// Dosya numarası; aynı kural.
    pub dosya_no: String,
    /// Dosyanın alacaklılarından biri; aynı kural.
    pub alacakli: String,
    /// Borçlunun adı; aynı kural.
    pub borclu: String,
    /// Dosya yılı (tam değer); "" = hepsi.
    pub yil: String,
    /// Dosya türü (tam değer: İcra Dosyası, MTS, Talimat Dosyası …); "" = hepsi.
    pub dosya_tur: String,
    /// Açılış tarihi aralığı (iki uç dahil); boş uç sınırsız.
    pub acilis_bas: Option<NaiveDate>,
    pub acilis_son: Option<NaiveDate>,
    /// Tebligat türü (borçlunun tebligatlarından biri). Düz metin: içinde geçen; `=` ile başlarsa tam eşleşme.
    pub tur: String,
    /// Tebligatın PTT / tebliğ durumu; aynı kural. `=` tek başına: durumu boş (henüz sorgulanmamış).
    pub teblig: String,
    /// Mazbata dosyaya döndü mü: "var" | "yok" | "" (hepsi).
    pub mazbata: String,
    /// Kesinleşme durumu kodu; "-" = henüz hesaplanmamış; "" = hepsi.
    pub kesinlesme: String,
    pub sayfa: usize,
    pub boyut: usize,
}

/// Listedeki bir tebligatın süzgeçlerde kullanılan alanları.
struct ListeTebligati {
    tur: String,
    ptt: String,
    mazbata: bool,
    veri: Value,
    /// Sabit süreli kesinleşmesi olan türlerde (103, kıymet takdiri) hesap için tebligat bilgisi.
    sabit: Option<(i16, durum::OdemeEmri)>,
}

/// Kesinleşme süzgecinde talimat dosyalarının değeri (gerçek bir kesinleşme durumu değildir).
pub const KES_TALIMAT: &str = "talimat";

/// Listeden seçilen değerler satır sonuyla ayrılır (birden çok seçim: herhangi birine uyan).
pub const AYRAC: char = '\n';

/// "Hariç" süzgeci: `!` + satır sonuyla ayrılmış değerler → (hariç tutulanlar). `!` tek başına hiçbirini hariç
/// tutmaz (hepsi seçili); yalnız boş değeri hariç tutmak için `!\n`.
pub(crate) fn haric_listesi(suzgec: &str) -> Option<Vec<&str>> {
    suzgec.strip_prefix('!').map(|r| if r.is_empty() { Vec::new() } else { r.split(AYRAC).collect() })
}

/// Listeden seçim mi (tam değerler ya da hariç listesi); değilse düz yazı.
fn listeden_mi(suzgec: &str) -> bool {
    suzgec.starts_with('=') || suzgec.starts_with('!')
}

/// Başlık kutusundaki metin süzgeci: boş = hepsi; `=değer` tam eşleşme (listeden seçilen; birden çok değer
/// satır sonuyla ayrılır, herhangi biri yeter); `!değer` listedekiler hariç hepsi; düz metin içinde geçen.
pub(crate) fn metin_uyar(suzgec: &str, deger: &str) -> bool {
    let d = || tr_kucuk(deger.trim());
    if let Some(haric) = haric_listesi(suzgec) {
        let d = d();
        return !haric.iter().any(|h| tr_kucuk(h.trim()) == d);
    }
    match suzgec.strip_prefix('=') {
        Some(tamlar) => {
            let d = d();
            tamlar.split(AYRAC).any(|tam| tr_kucuk(tam.trim()) == d)
        }
        None => suzgec.trim().is_empty() || tr_kucuk(deger).contains(tr_kucuk(suzgec.trim()).as_str()),
    }
}

/// Kodlu (yalnız listeden seçilen) süzgeçlerin ortak kuralı: boş = hepsi; `!…` = listedekiler hariç; yoksa
/// seçilenlerden biri. `uyar`: bir seçimin değere uyup uymadığı.
fn kodlu_uyar(suzgec: &str, uyar: impl Fn(&str) -> bool) -> bool {
    if suzgec.is_empty() {
        return true;
    }
    match haric_listesi(suzgec) {
        Some(haric) => !haric.iter().any(|h| uyar(h)),
        None => suzgec.split(AYRAC).any(uyar),
    }
}

/// Kodlu (yalnız listeden seçilen) süzgeç: boş = hepsi, yoksa seçilen değerlerden biri.
fn kod_uyar(suzgec: &str, deger: &str) -> bool {
    kodlu_uyar(suzgec, |s| s == deger)
}

fn mazbata_uyar(suzgec: &str, var: bool) -> bool {
    kodlu_uyar(suzgec, |s| match s {
        "var" => var,
        "yok" => !var,
        _ => false,
    })
}

fn kesinlesme_uyar(suzgec: &str, kod: &str) -> bool {
    kodlu_uyar(suzgec, |s| match s {
        "-" => kod.is_empty(),
        k => k == kod,
    })
}

/// Seçenek listesi: değere göre adet, çoktan aza (eşitlikte ada göre).
fn secenek_listesi(sayim: HashMap<String, i64>, etiket: &dyn Fn(&str) -> String) -> Vec<Value> {
    secenek_sinirli(sayim, etiket, usize::MAX)
}

/// Uzun olabilecek listeler (borçlu, alacaklı, daire) için en çok `en_cok` seçenek; kalanına yazarak ulaşılır
/// (yazılan metin o kutunun kendi seçeneklerini de daraltır, bkz. [`borclu_listesi`]).
pub const SECENEK_SINIRI: usize = 300;

pub(crate) fn secenek_sinirli(sayim: HashMap<String, i64>, etiket: &dyn Fn(&str) -> String, en_cok: usize) -> Vec<Value> {
    let mut v: Vec<(String, i64)> = sayim.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    v.into_iter().take(en_cok).map(|(d, n)| json!({"deger": d, "etiket": etiket(&d), "adet": n})).collect()
}

/// Bir satırın künye süzgeçleri (daire, alacaklı, borçlu, yıl, tür). Seçenek sayımında bir kutunun
/// kendi süzgeci dışarıda tutulur; ancak düz yazıysa (listeden seçilmemişse) uygulanır, böylece yazılan
/// metin o kutunun seçeneklerini daraltır ve sınırın ötesindeki adlar da bulunur.
#[derive(Clone, Copy, PartialEq)]
enum Kunye {
    Birim,
    DosyaNo,
    Alacakli,
    Borclu,
    Yil,
    Tur,
}

/// MTS'den icra dairesine geçmiş dosya: dosyada, dosyanın açılışından ÖNCE düzenlenmiş bir ödeme emri tebligatı var
/// (UYAP, MTS'nin ödeme emrini ve mazbatasını yeni esas dosyasına taşır; 7155 s. K. md. 8/2: yeni ödeme emri yok, süre
/// baştan başlamaz). Veritabanında 5.219 abonelik dosyasının 5.217'sinde görüldü (20.11.2026). Tebliğ imkânsızlığıyla
/// gelen dosyada da MTS ödeme emri vardır; yeni dairenin ödeme emri ayrıca gelir, hesap tebliğ edilen en yenisini alır.
pub const MTS_KAYNAKLI_SQL: &str = "(d.tur <> 'MTS' AND EXISTS (SELECT 1 FROM tebligat_barkod mtb
        WHERE mtb.dosya_id = d.id AND mtb.tebligat_turu = 'Ödeme Emri' AND mtb.evrak_gunu < d.acilis_tarihi::date))";
/// MTS (Merkezi Takip Sistemi) dosyası mı. UYAP tür kodu canlıda doğrulanmadı (kodda 294 ve 36 geçiyor); ad esas alınır.
pub fn mts_mi(_tur_kod: i32, tur: &str) -> bool {
    tur == "MTS" || tr_kucuk(tur).contains("merkezi takip")
}

/// "Dosya türü" süzgecinde MTS'den gelen dosyaların değeri: "İcra Dosyası (MTS'den)".
pub const MTS_KAYNAKLI_EKI: &str = " (MTS'den)";

/// İcra dosyaları borçlu başına satır: dosya, borçlu, alacaklı, takip aşaması, kesinleşme ve tebliğ
/// durumu, borçluya giden BÜTÜN tebligatlar (barkod, tür, PTT durumu, mazbata). Borçlu kaydı olmayan
/// dosya da tek satırla gelir (`bag` boş) — kapalı dosyaların çoğunda yalnız künye kayıtlıdır.
/// Sıra: aşama günü yeniden eskiye, sonra dosya numarası.
///
/// Künye süzgeçleri: daire, alacaklı, borçlu (yazı: içinde geçen; `=`: tam), yıl ve dosya türü (tam),
/// açılış tarihi aralığı, dosya durumu (açık / kapalı / hepsi).
///
/// Tebligat süzgeçleri (tür, tebliğ, mazbata) aynı tebligatta birlikte aranır: "Ödeme Emri + İADE" seçilince
/// iade dönen ödeme emri olan borçlular gelir. Satırdaki tebligatların hepsi gösterilir; süzgece uyanlar
/// `uyan: true` ile işaretlenir.
///
/// `secenekler`: her süzgeç için, DİĞER süzgeçler uygulanmışken kalan değerler ve satır adetleri — kullanıcı
/// boş sonuç verecek bir seçenek görmez.
pub fn borclu_listesi<C: GenericClient>(c: &mut C, f: &Filtre) -> Result<Value, String> {
    borclu_listesi_ic(c, f, None)
}

/// Süzgece uyan BÜTÜN dosyaların kimlikleri (sayfalama yok; listedeki sırayla, tekil). "Tümünü seç" ve
/// seçili dosyalara işlem için; süzgeç mantığı listeyle aynı yerdedir.
pub fn suzulen_dosyalar<C: GenericClient>(c: &mut C, f: &Filtre) -> Result<Vec<i64>, String> {
    let mut idler = Vec::new();
    borclu_listesi_ic(c, f, Some(&mut idler))?;
    Ok(idler)
}

fn borclu_listesi_ic<C: GenericClient>(c: &mut C, f: &Filtre, kimlikler: Option<&mut Vec<i64>>) -> Result<Value, String> {
    let durum_kosulu = match f.durum.as_str() {
        "acik" => "AND d.durum_kod = 0",
        "kapali" => "AND d.durum_kod <> 0",
        _ => "",
    };
    let sql = format!(
        "SELECT dt.id, d.id, b.ad, d.dosya_no, d.durum, d.durum_kod, d.islem_durumu, COALESCE({borclu}, ''),
                COALESCE(dt.takip_asamasi, ''), dt.takip_asamasi_tarihi, COALESCE(dt.kesinlesme_durumu, ''), dt.kesinlesme_tarihi,
                COALESCE(dt.tebligat_durumu, ''), dt.tebligat_durum_tarihi, COALESCE(dt.tebligat_sekli, ''),
                COALESCE(dt.uyapta_gorulmedi IS NOT NULL, false), COALESCE(dt.itiraz_edildi_mi, false),
                ARRAY(SELECT {alacakli} FROM dosya_taraf x JOIN taraf a ON a.id = x.taraf_id
                       WHERE x.dosya_id = d.id AND x.rol = 'alacakli' ORDER BY x.sira, x.id),
                b.birim_id, b.turu3, d.tur_kod, d.tur, d.acilis_tarihi::date, d.yil, {mts}
           FROM dosya d JOIN birim b ON b.id = d.birim_id
           LEFT JOIN dosya_taraf dt ON dt.dosya_id = d.id AND dt.rol = 'borclu'
           LEFT JOIN taraf t ON t.id = dt.taraf_id
          WHERE d.yargi_turu = 2 {durum_kosulu}
            AND ($1::text = '' OR dt.takip_asamasi = $1)
            AND ($2::bigint IS NULL OR d.id IN (SELECT u.dosya_id FROM dosya_listesi_uyesi u WHERE u.liste_id = $2))
          ORDER BY dt.takip_asamasi_tarihi DESC NULLS LAST, d.yil DESC, d.sira_no DESC, dt.sira, dt.id",
        borclu = ad_sql("t"),
        alacakli = ad_sql("a"),
        mts = MTS_KAYNAKLI_SQL,
    );
    if let Some(l) = f.liste {
        crate::icra_listeler::liste_dosyalari(c, l)?; // silinmiş liste: boş ekran değil, uyarı
    }
    let satir_kayitlari = c.query(&sql, &[&f.asama, &f.liste]).map_err(hata)?;

    // Borçluya bağlı tebligatlar (bankalara giden haciz ihbarnameleri gibi borçlusuz kayıtlar dosya panelinde kalır).
    let mut tebligatlar: HashMap<i64, Vec<ListeTebligati>> = HashMap::new();
    for s in c
        .query(
            "SELECT tb.borclu_id, tb.id, tb.tebligat_turu, tb.evrak_tarihi, tb.barkod, tb.elektronik_tebligat, tb.ptt_durumu,
                    tb.son_islem_tarihi, tb.teslim_sekli, tb.tebligat_mazbatasi_var, tb.tebligat_mazbatasi_aciklama,
                    tb.birim_evrak_no, tb.evrak_aciklama, tb.evrak_gunu, tb.son_islem_zamani::date
               FROM tebligat_barkod tb JOIN dosya d ON d.id = tb.dosya_id
              WHERE tb.borclu_id IS NOT NULL AND d.yargi_turu = 2
              ORDER BY tb.evrak_gunu DESC NULLS LAST, tb.birim_evrak_no DESC",
            &[],
        )
        .map_err(hata)?
    {
        let (tur, ptt, mazbata): (String, String, bool) = (s.get(2), s.get(6), s.get(9));
        let veri = json!({
            "id": s.get::<_, i64>(1), "tur": tur, "evrak_tarihi": s.get::<_, String>(3), "barkod": s.get::<_, String>(4),
            "elektronik": s.get::<_, bool>(5), "ptt_durumu": ptt, "son_islem_tarihi": s.get::<_, String>(7),
            "teslim_sekli": s.get::<_, String>(8), "mazbata_var": mazbata, "mazbata": s.get::<_, String>(10),
        });
        let sabit = match durum::tebligat_kesinlesmesi(&tur) {
            durum::TebligatKesinlesmesi::SabitGun(gun) => Some((gun, durum::OdemeEmri {
                birim_evrak_no: s.get(11),
                evrak_aciklama: s.get(12),
                evrak_tarihi: s.get(3),
                evrak_gunu: s.get(13),
                barkod: s.get(4),
                elektronik_tebligat: s.get(5),
                ptt_durumu: ptt.clone(),
                son_islem_tarihi: s.get(7),
                son_islem_gunu: s.get(14),
                teslim_sekli: s.get(8),
                tebligat_mazbatasi_var: mazbata,
                tebligat_mazbatasi_aciklama: s.get(10),
            })),
            _ => None,
        };
        tebligatlar.entry(s.get(0)).or_default().push(ListeTebligati { tur, ptt, mazbata, veri, sabit });
    }
    let tatiller = veri::resmi_tatiller(c)?;
    let bugun = chrono::Local::now().date_naive();

    let (tur_var, teblig_var, mazbata_var) = (!f.tur.trim().is_empty(), !f.teblig.trim().is_empty(), !f.mazbata.is_empty());
    let aranan: Vec<String> = tr_kucuk(&f.q).split_whitespace().map(str::to_string).collect();
    let bos: Vec<ListeTebligati> = Vec::new();
    let mut say_tur: HashMap<String, i64> = HashMap::new();
    let mut say_teblig: HashMap<String, i64> = HashMap::new();
    let mut say_mazbata: HashMap<String, i64> = HashMap::new();
    let mut say_kes: HashMap<String, i64> = HashMap::new();
    let mut say_birim: HashMap<String, i64> = HashMap::new();
    let mut say_dosya_no: HashMap<String, i64> = HashMap::new();
    let mut say_alacakli: HashMap<String, i64> = HashMap::new();
    let mut say_borclu: HashMap<String, i64> = HashMap::new();
    let mut say_yil: HashMap<String, i64> = HashMap::new();
    let mut say_dosya_tur: HashMap<String, i64> = HashMap::new();
    let ekle = |sayim: &mut HashMap<String, i64>, degerler: BTreeSet<String>| {
        for d in degerler {
            *sayim.entry(d).or_default() += 1;
        }
    };
    // Bir kutunun kendi seçenekleri sayılırken o kutunun süzgeci: listeden seçildiyse (`=` / kodlu) yok sayılır,
    // düz yazıysa uygulanır.
    let yazi = |s: &str| !s.is_empty() && !listeden_mi(s);
    let mut satirlar: Vec<(Option<i64>, Value)> = Vec::new();
    let mut dosyalar: BTreeSet<i64> = BTreeSet::new();
    for s in satir_kayitlari {
        let (birim, dosya_no, borclu): (String, String, String) = (s.get(2), s.get(3), s.get(7));
        let alacaklilar: Vec<String> = s.get(17);
        let alacakli = alacaklilar.join(", ");
        let (dosya_tur, acilis, yil): (String, Option<NaiveDate>, i32) = (s.get(21), s.get(22), s.get(23));
        // MTS'den icra dairesine geçen dosya, "Dosya türü" süzgecinde ayrı değerdir.
        let mts_kaynakli: bool = s.get(24);
        let tur_suzgec = if mts_kaynakli { format!("{dosya_tur}{MTS_KAYNAKLI_EKI}") } else { dosya_tur.clone() };
        let yil_metni = if yil > 0 { yil.to_string() } else { String::new() };
        if !aranan.is_empty() {
            let metin = tr_kucuk(&format!("{birim} {dosya_no} {borclu} {alacakli}"));
            if !aranan.iter().all(|k| metin.contains(k)) {
                continue;
            }
        }
        if f.acilis_bas.is_some_and(|b| acilis.is_none_or(|a| a < b)) || f.acilis_son.is_some_and(|son| acilis.is_none_or(|a| a > son)) {
            continue;
        }
        // Künye süzgeçleri; `haric` verilen kutu (kendi seçenekleri sayılırken) yalnız düz yazıysa uygulanır.
        let kunye_uyar = |haric: Option<Kunye>| {
            let uygula = |k: Kunye, deger: &str| haric != Some(k) || yazi(deger);
            // Alacaklı: "hariç" süzgecinde hariç tutulan bir alacaklısı olan dosya gizlenir; diğerlerinde alacaklılardan biri yeter.
            let alacakli_uyar = || match f.alacakli.starts_with('!') {
                true => alacaklilar.iter().all(|a| metin_uyar(&f.alacakli, a)),
                false => alacaklilar.iter().any(|a| metin_uyar(&f.alacakli, a)),
            };
            (!uygula(Kunye::Birim, &f.birim) || metin_uyar(&f.birim, &birim))
                && (!uygula(Kunye::DosyaNo, &f.dosya_no) || metin_uyar(&f.dosya_no, &dosya_no))
                && (!uygula(Kunye::Alacakli, &f.alacakli) || f.alacakli.is_empty() || alacakli_uyar())
                && (!uygula(Kunye::Borclu, &f.borclu) || metin_uyar(&f.borclu, &borclu))
                && (haric == Some(Kunye::Yil) || kod_uyar(&f.yil, &yil_metni))
                && (haric == Some(Kunye::Tur) || kod_uyar(&f.dosya_tur, &tur_suzgec))
        };
        let kunye_tamam = kunye_uyar(None);
        let bag: Option<i64> = s.get(0);
        let (kes, kes_t): (String, Option<NaiveDate>) = (s.get(10), s.get(11));
        let talimat = durum::talimat_mi(s.get(20), &dosya_tur);
        // Talimat dosyasında kesinleşme yok: süzgeçte "Henüz hesaplanmadı"ya karışmasın diye ayrı değer.
        let kes_suzgec = if talimat { KES_TALIMAT.to_string() } else { kes.clone() };
        let tebl = bag.and_then(|b| tebligatlar.get(&b)).unwrap_or(&bos);
        let kes_uyar = kesinlesme_uyar(&f.kesinlesme, &kes_suzgec);
        // Hangi süzgeçler hesaba katılsın: bir boyutun seçenekleri hesaplanırken o boyut dışarıda tutulur.
        let teb_uyar = |t: &ListeTebligati, tur: bool, teblig: bool, mazbata: bool| {
            (!tur || metin_uyar(&f.tur, &t.tur)) && (!teblig || metin_uyar(&f.teblig, &t.ptt)) && (!mazbata || mazbata_uyar(&f.mazbata, t.mazbata))
        };
        if kes_uyar && kunye_tamam {
            ekle(&mut say_tur, tebl.iter().filter(|t| teb_uyar(t, false, teblig_var, mazbata_var)).map(|t| t.tur.clone()).collect());
            ekle(&mut say_teblig, tebl.iter().filter(|t| teb_uyar(t, tur_var, false, mazbata_var)).map(|t| t.ptt.clone()).collect());
            ekle(
                &mut say_mazbata,
                tebl.iter()
                    .filter(|t| teb_uyar(t, tur_var, teblig_var, false))
                    .map(|t| if t.mazbata { "var" } else { "yok" }.to_string())
                    .collect(),
            );
        }
        let suzgec_var = tur_var || teblig_var || mazbata_var;
        let teb_tamam = !suzgec_var || tebl.iter().any(|t| teb_uyar(t, tur_var, teblig_var, mazbata_var));
        if teb_tamam && kunye_tamam {
            *say_kes.entry(if kes_suzgec.is_empty() { "-".to_string() } else { kes_suzgec.clone() }).or_default() += 1;
        }
        if kes_uyar && teb_tamam {
            if kunye_uyar(Some(Kunye::Birim)) {
                *say_birim.entry(birim.clone()).or_default() += 1;
            }
            if kunye_uyar(Some(Kunye::DosyaNo)) {
                *say_dosya_no.entry(dosya_no.clone()).or_default() += 1;
            }
            if kunye_uyar(Some(Kunye::Alacakli)) {
                let uyanlar: BTreeSet<String> =
                    alacaklilar.iter().filter(|a| !yazi(&f.alacakli) || metin_uyar(&f.alacakli, a)).cloned().collect();
                ekle(&mut say_alacakli, uyanlar);
            }
            if !borclu.is_empty() && kunye_uyar(Some(Kunye::Borclu)) {
                *say_borclu.entry(borclu.clone()).or_default() += 1;
            }
            if !yil_metni.is_empty() && kunye_uyar(Some(Kunye::Yil)) {
                *say_yil.entry(yil_metni.clone()).or_default() += 1;
            }
            if !dosya_tur.is_empty() && kunye_uyar(Some(Kunye::Tur)) {
                *say_dosya_tur.entry(tur_suzgec.clone()).or_default() += 1;
            }
        }
        if !(kes_uyar && teb_tamam && kunye_tamam) {
            continue;
        }
        let dosya: i64 = s.get(1);
        dosyalar.insert(dosya);
        let (asama, asama_t): (String, Option<NaiveDate>) = (s.get(8), s.get(9));
        let (tebl_d, tebl_t, tebl_s): (String, Option<NaiveDate>, String) = (s.get(12), s.get(13), s.get(14));
        satirlar.push((bag, json!({
            "bag": bag, "dosya": dosya, "birim": birim, "dosya_no": dosya_no, "dosya_tur": dosya_tur, "mts_kaynakli": mts_kaynakli,
            "dosya_durumu": s.get::<_, String>(4), "acik": s.get::<_, i32>(5) == 0, "acilis_tarihi": gun(acilis),
            "islem_durumu": s.get::<_, String>(6), "borclu": borclu, "alacakli": alacakli,
            "asama": asama, "asama_etiket": if bag.is_some() { TakipAsamasi::etiket_bul(&asama) } else { String::new() },
            "asama_tarihi": gun(asama_t),
            "kesinlesme": if bag.is_some() && !talimat { durum::kesinlesme_metni(&kes, kes_t) } else { String::new() },
            "kesinlesme_durumu": kes, "kesinlesme_tarihi": gun(kes_t), "talimat": talimat,
            "tebligat": if bag.is_some() { durum::tebligat_metni(&tebl_d, tebl_t, &tebl_s) } else { String::new() },
            "tebligat_durumu": tebl_d,
            "uyapta_gorulmedi": s.get::<_, bool>(15), "itiraz": s.get::<_, bool>(16),
            "uyap": uyap_karti(&s.get::<_, String>(18), &birim, &dosya_no, s.get(20), &dosya_tur, &s.get::<_, String>(19),
                               s.get::<_, String>(4).as_str(), s.get(5)),
        })));
    }
    if let Some(out) = kimlikler {
        let mut gorulen = std::collections::HashSet::new();
        out.extend(satirlar.iter().filter_map(|(_, s)| s["dosya"].as_i64()).filter(|d| gorulen.insert(*d)));
        return Ok(Value::Null);
    }
    let toplam = satirlar.len();
    let boyut = f.boyut.clamp(1, 500);
    let sayfa = f.sayfa.max(1);
    let suzgec_var = tur_var || teblig_var || mazbata_var;
    let dilim: Vec<Value> = satirlar
        .into_iter()
        .skip((sayfa - 1) * boyut)
        .take(boyut)
        .map(|(bag, mut satir)| {
            // Borçlunun bütün tebligatları; süzgeç varsa uyanlar işaretlenir. Kesinleşme tebligat başına gösterilir:
            // ödeme emrinde borçlunun hesabı, 103 / kıymet takdirinde sabit süre, diğer türlerde yok.
            let borclu_kes = satir["kesinlesme"].clone();
            let talimat = satir["talimat"].as_bool().unwrap_or(false);
            let liste: Vec<Value> = bag
                .and_then(|b| tebligatlar.get(&b))
                .unwrap_or(&bos)
                .iter()
                .map(|t| {
                    let mut v = t.veri.clone();
                    v["uyan"] = json!(
                        suzgec_var && metin_uyar(&f.tur, &t.tur) && metin_uyar(&f.teblig, &t.ptt) && mazbata_uyar(&f.mazbata, t.mazbata)
                    );
                    v["kesinlesme"] = match (durum::tebligat_kesinlesmesi(&t.tur), &t.sabit) {
                        _ if talimat => json!(""),
                        (durum::TebligatKesinlesmesi::Borclu, _) => borclu_kes.clone(),
                        (durum::TebligatKesinlesmesi::SabitGun(_), Some((gun, oe))) => {
                            let (k, kt) = durum::borclu_kesinlesme_hesapla(false, std::slice::from_ref(oe), &tatiller, bugun, None, Some(*gun));
                            json!(durum::kesinlesme_metni(&k, kt))
                        }
                        _ => json!(""),
                    };
                    v["kesinlesme_yok"] = json!(talimat || durum::tebligat_kesinlesmesi(&t.tur) == durum::TebligatKesinlesmesi::Yok);
                    if talimat {
                        v["kesinlesme_neden"] = json!(durum::TALIMAT_KESINLESME_YOK);
                    }
                    v
                })
                .collect();
            satir["tebligatlar"] = Value::Array(liste);
            satir
        })
        .collect();
    let ayni = |d: &str| d.to_string();
    let mut yillar = secenek_listesi(say_yil, &ayni);
    yillar.sort_by(|a, b| b["deger"].as_str().cmp(&a["deger"].as_str()));
    Ok(json!({
        "toplam": toplam, "dosya_sayisi": dosyalar.len(), "sayfa": sayfa, "boyut": boyut, "satirlar": dilim,
        "secenek_siniri": SECENEK_SINIRI,
        "secenekler": {
            "birim": secenek_sinirli(say_birim, &ayni, SECENEK_SINIRI),
            "dosya_no": secenek_sinirli(say_dosya_no, &ayni, SECENEK_SINIRI),
            "alacakli": secenek_sinirli(say_alacakli, &ayni, SECENEK_SINIRI),
            "borclu": secenek_sinirli(say_borclu, &ayni, SECENEK_SINIRI),
            "yil": yillar,
            "dosya_tur": secenek_listesi(say_dosya_tur, &ayni),
            "tur": secenek_listesi(say_tur, &|d| if d.is_empty() { "(türü yok)".to_string() } else { d.to_string() }),
            "teblig": secenek_listesi(say_teblig, &|d| if d.is_empty() { "Henüz sorgulanmadı".to_string() } else { d.to_string() }),
            "mazbata": secenek_listesi(say_mazbata, &|d| if d == "var" { "Döndü" } else { "Dönmedi" }.to_string()),
            "kesinlesme": secenek_listesi(say_kes, &|d| match d {
                "-" => "Henüz hesaplanmadı".to_string(),
                KES_TALIMAT => "Talimat dosyası (kesinleşme yok)".to_string(),
                _ => KesinlesmeDurumu::etiket_bul(d),
            }),
        },
    }))
}

/// Dosya penceresi: künye, takip türü ve uygulanan itiraz süresi, taraflar (borçlularda kesinleşme
/// / tebliğ / takip aşaması), tebligatlar. Dosya yoksa `None`.
pub fn dosya_ayrintisi<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Option<Value>, String> {
    let Some(d) = c
        .query_opt(
            &format!(
            "SELECT b.ad, d.dosya_no, d.durum, d.durum_kod, d.tur, to_char(d.acilis_tarihi, 'YYYY-MM-DD'), d.yargi_turu,
                    d.islem_durumu, d.islem_durumu_notu, d.bekleme_bitis_tarihi, to_char(d.son_senkron, 'YYYY-MM-DD HH24:MI'),
                    i.takibin_turu, i.takibin_yolu, i.takibin_sekli, i.alacak_kalemi_toplam::text, i.vekalet_ucreti::text,
                    i.tahsil_harci::text, b.birim_id, b.turu3, d.tur_kod,
                    i.takibin_turu_aciklama, i.takibin_yolu_aciklama, i.takibin_sekli_aciklama, i.ornek_no,
                    to_char(i.ayrinti_zamani, 'YYYY-MM-DD HH24:MI'), {mts}, b.turu2
               FROM dosya d JOIN birim b ON b.id = d.birim_id LEFT JOIN icra_takip_detay i ON i.dosya_id = d.id
              WHERE d.id = $1",
            mts = MTS_KAYNAKLI_SQL
        ),
            &[&dosya],
        )
        .map_err(hata)?
    else {
        return Ok(None);
    };
    let kod = |i: usize| d.get::<_, Option<String>>(i).unwrap_or_default();
    let kurallar = veri::kesinlesme_kurallari(c)?;
    let talimat = durum::talimat_mi(d.get(19), &d.get::<_, String>(4));
    let kural = veri::kesinlesme_kurali_sec(&kurallar, &kod(11), &kod(12), &kod(13)).filter(|_| !talimat);
    let islem: String = d.get(7);
    let yargi_kod: i16 = d.get(6);
    let mut kunye = json!({
        "id": dosya, "birim": d.get::<_, String>(0), "dosya_no": d.get::<_, String>(1), "durum": d.get::<_, String>(2),
        "acik": d.get::<_, i32>(3) == 0, "tur": d.get::<_, String>(4), "acilis_tarihi": d.get::<_, Option<String>>(5),
        "yargi_turu": veri::YargiTuru::coz(d.get(6)).map(|y| y.etiket()),
        // Sayısal yargı türü: dosya penceresi 2 (icra) dışında dava kipinde açılır (15.12.2026).
        "yargi_kod": yargi_kod,
        "islem_durumu": islem, "islem_durumu_etiket": IslemDurumu::etiket_bul(&islem),
        "islem_durumu_notu": d.get::<_, String>(8), "bekleme_bitis": gun(d.get(9)), "son_guncelleme": d.get::<_, String>(10),
        "talimat": talimat, "mts_kaynakli": d.get::<_, bool>(25),
        "mts_icraya_gecti": mts_mi(d.get(19), &d.get::<_, String>(4)) && d.get::<_, String>(2).contains("Borcun Tamamının Ödenmemesi"),
        "uyap": uyap_karti(&d.get::<_, String>(17), &d.get::<_, String>(0), &d.get::<_, String>(1), d.get(19),
                           &d.get::<_, String>(4), &d.get::<_, String>(18), &d.get::<_, String>(2), d.get(3)),
    });
    // Dava dosyasında UYAP kartı kendi mahkeme türü koduyla aranır (tazeKart önce `birimTuru2`yi dener).
    if yargi_kod != veri::YargiTuru::Icra.kod() {
        if let Some(kod) = crate::dava_veri::mahkeme_turu_kodu(&d.get::<_, String>(26), &d.get::<_, String>(0)) {
            kunye["uyap"]["birimTuru2"] = json!(kod);
        }
    }
    let adlar = TakipAdlari::oku(c)?;
    let ad = |i: usize, kademe: i16| {
        let kayitli = kod(i);
        if kayitli.is_empty() { adlar.ad(kademe, &kod(11), &kod(12), &kod(13)) } else { kayitli }
    };
    let sekli_adi = ad(22, 3);
    let takip = json!({
        "okundu": d.get::<_, Option<String>>(11).is_some(), "turu": kod(11), "yolu": kod(12), "sekli": kod(13),
        "turu_ad": ad(20, 1), "yolu_ad": ad(21, 2), "sekli_ad": sekli_adi,
        "ornek_no": if kod(23).is_empty() { crate::icra_kayit::ornek_no(&sekli_adi) } else { kod(23) },
        "okunma": d.get::<_, Option<String>>(24),
        "alacak_toplam": d.get::<_, Option<String>>(14), "vekalet_ucreti": d.get::<_, Option<String>>(15),
        "tahsil_harci": d.get::<_, Option<String>>(16),
        "kesinlesme_suresi_gun": kural.and_then(|k| k.kesinlesme_suresi_gun), "kural": kural.map(|k| k.ad.clone()),
        "itiraz_gun": kural.and_then(|k| k.itiraz_gun), "itiraz_durdurur": kural.map_or(true, |k| k.itiraz_durdurur),
        "dayanak": kural.map(|k| k.dayanak.clone()).unwrap_or_default(),
        "kesinlesme_yok": if talimat {
            json!(durum::TALIMAT_KESINLESME_YOK)
        } else if kural.is_some_and(|k| k.kesinlesme_suresi_gun.is_none()) {
            json!(TUR_KESINLESME_YOK)
        } else {
            Value::Null
        },
    });

    let sql = format!(
        "SELECT dt.id, dt.rol, {ad}, t.tur, t.tckn, t.mersis_no, t.vergi_no, dt.uyapta_gorulmedi IS NOT NULL,
                dt.takip_asamasi, dt.takip_asamasi_tarihi, dt.kesinlesme_durumu, dt.kesinlesme_tarihi,
                dt.tebligat_durumu, dt.tebligat_durum_tarihi, dt.tebligat_sekli, dt.itiraz_edildi_mi, dt.itiraz_tarihi,
                COALESCE((SELECT string_agg(btrim(v.ad || ' ' || v.soyad), ', ' ORDER BY v.id) FROM dosya_taraf_vekiller dv
                           JOIN vekil v ON v.id = dv.vekil_id WHERE dv.dosyataraf_id = dt.id), ''),
                dt.kesinlesme_elle_tarihi
           FROM dosya_taraf dt JOIN taraf t ON t.id = dt.taraf_id WHERE dt.dosya_id = $1 ORDER BY dt.sira, dt.id",
        ad = ad_sql("t")
    );
    let mut taraflar = Vec::new();
    for s in c.query(&sql, &[&dosya]).map_err(hata)? {
        let rol: String = s.get(1);
        let (asama, asama_t): (String, Option<NaiveDate>) = (s.get(8), s.get(9));
        let (kes, kes_t): (String, Option<NaiveDate>) = (s.get(10), s.get(11));
        let (tebl, tebl_t, tebl_s): (String, Option<NaiveDate>, String) = (s.get(12), s.get(13), s.get(14));
        let kimlik = [s.get::<_, Option<String>>(4), s.get::<_, Option<String>>(5), Some(s.get::<_, String>(6))]
            .into_iter()
            .flatten()
            .find(|k| !k.is_empty());
        taraflar.push(json!({
            "bag": s.get::<_, i64>(0), "rol": rol, "rol_etiket": Rol::etiket_bul(&rol), "ad": s.get::<_, String>(2),
            "tuzel": s.get::<_, String>(3) == "tuzel", "kimlik": kimlik, "uyapta_gorulmedi": s.get::<_, bool>(7),
            "vekiller": s.get::<_, String>(17),
            "asama": asama, "asama_metni": durum::takip_asamasi_metni(&asama, asama_t),
            "kesinlesme_durumu": kes, "kesinlesme": durum::kesinlesme_metni(&kes, kes_t),
            "tebligat": durum::tebligat_metni(&tebl, tebl_t, &tebl_s), "teblig_kodu": tebl,
            "itiraz": s.get::<_, bool>(15), "itiraz_tarihi": gun(s.get(16)), "kesinlesme_elle_tarihi": gun(s.get(18)),
            "kesinlesme_tarihi": kes_t.map(|t| t.to_string()), "tebligat_tarihi": tebl_t.map(|t| t.to_string()),
        }));
    }

    // Tarafların telefonları (kişiye bağlı; `taraf_telefon`).
    let mut telefonlar = crate::taraf_telefon::dosya_telefonlari(c, dosya)?;
    for t in taraflar.iter_mut() {
        let bag = t["bag"].as_i64().unwrap_or_default();
        t["telefonlar"] = Value::Array(telefonlar.remove(&bag).unwrap_or_default());
    }

    // Borçluların Mernis kıyası ve son yeniden tebliğ talebi (sağ tık menüsü ve kart).
    for s in c
        .query(
            "SELECT x.id, m.kategori, m.adres, m.teblig_adresi, m.aciklama, to_char(m.zaman, 'DD.MM.YYYY HH24:MI'),
                    y.sonuc, to_char(y.zaman, 'DD.MM.YYYY HH24:MI'), y.mesaj, y.tur
               FROM dosya_taraf x LEFT JOIN borclu_mernis m ON m.dosyataraf_id = x.id
               LEFT JOIN LATERAL (SELECT sonuc, zaman, mesaj, tur FROM yeniden_teblig_talebi yt WHERE yt.dosyataraf_id = x.id
                                   ORDER BY zaman DESC, id DESC LIMIT 1) y ON true
              WHERE x.dosya_id = $1 AND x.rol = 'borclu' AND (m.dosyataraf_id IS NOT NULL OR y.sonuc IS NOT NULL)",
            &[&dosya],
        )
        .map_err(hata)?
    {
        let bag: i64 = s.get(0);
        let Some(t) = taraflar.iter_mut().find(|t| t["bag"] == bag) else { continue };
        if let Some(k) = s.get::<_, Option<String>>(1) {
            let tur = crate::icra_mernis::talep_turu(&k);
            t["mernis"] = json!({"kategori": k, "etiket": crate::icra_mernis::kategori_etiketi(&k), "adres": s.get::<_, String>(2),
                                 "teblig_adresi": s.get::<_, String>(3), "aciklama": s.get::<_, String>(4), "zaman": s.get::<_, String>(5),
                                 "talep_turu": tur.map(|x| x.1), "tutar": tur.map(|x| x.2)});
        }
        if let Some(sonuc) = s.get::<_, Option<String>>(6) {
            t["yeniden_talep"] = json!({"sonuc": sonuc, "zaman": s.get::<_, Option<String>>(7), "mesaj": s.get::<_, Option<String>>(8),
                                        "tur": s.get::<_, Option<i16>>(9)});
        }
    }

    let sql = format!(
        "SELECT tb.id, tb.birim_evrak_no, tb.tebligat_turu, tb.evrak_aciklama, tb.evrak_tarihi, tb.barkod,
                tb.elektronik_tebligat, tb.ptt_durumu, tb.son_islem_tarihi, tb.teslim_sekli, tb.tebligat_mazbatasi_var,
                tb.tebligat_mazbatasi_aciklama, tb.yeniden_teblig_talep_edildi, tb.borclu_id, {ad},
                (SELECT count(*) FROM ptt_hareket h WHERE h.tebligat_id = tb.id), tb.zarf_icerigi, tb.haciz_sirasi
           FROM tebligat_barkod tb LEFT JOIN dosya_taraf dt ON dt.id = tb.borclu_id LEFT JOIN taraf t ON t.id = dt.taraf_id
          WHERE tb.dosya_id = $1 ORDER BY tb.evrak_gunu DESC NULLS LAST, tb.birim_evrak_no DESC",
        ad = ad_sql("t")
    );
    let mut tebligatlar = Vec::new();
    for s in c.query(&sql, &[&dosya]).map_err(hata)? {
        let aciklama: String = s.get(3);
        let borclu: Option<i64> = s.get(13);
        tebligatlar.push(json!({
            "id": s.get::<_, i64>(0), "evrak_no": s.get::<_, i32>(1), "tur": s.get::<_, String>(2),
            "muhatap": teb::tebligat_muhatabi(&aciklama).0, "aciklama": aciklama, "evrak_tarihi": s.get::<_, String>(4),
            "barkod": s.get::<_, String>(5), "elektronik": s.get::<_, bool>(6), "ptt_durumu": s.get::<_, String>(7),
            "son_islem_tarihi": s.get::<_, String>(8), "teslim_sekli": s.get::<_, String>(9),
            "mazbata_var": s.get::<_, bool>(10), "mazbata": s.get::<_, String>(11),
            "yeniden_teblig_talebi": s.get::<_, bool>(12), "borclu_bag": borclu,
            "borclu": borclu.map(|_| s.get::<_, String>(14)), "hareket_sayisi": s.get::<_, i64>(15),
            "grup": teb::tebligat_grubu(&s.get::<_, String>(2)), "zarf_icerigi": s.get::<_, String>(16),
            "haciz_sirasi": s.get::<_, Option<i16>>(17), "haciz_turu": teb::haciz_turu_mu(&s.get::<_, String>(2)),
        }));
    }
    // Evrak listesinde olup tebligat kaydı olmayan zarflar (alınamamış) ve nedeni.
    let alinamayan: Vec<Value> = c
        .query(
            "SELECT e.birim_evrak_no, e.evrak_turu, e.aciklama, to_char(e.evrak_tarihi, 'DD/MM/YYYY'), e.tebligat_notu FROM evrak e
              WHERE e.dosya_id = $1 AND e.evrak_turu IN ($2, $3)
                AND NOT EXISTS (SELECT 1 FROM tebligat_barkod tb WHERE tb.dosya_id = e.dosya_id AND tb.birim_evrak_no = e.birim_evrak_no)
              ORDER BY e.evrak_tarihi DESC NULLS LAST, e.birim_evrak_no DESC",
            &[&dosya, &teb::HEDEF_TUR, &teb::MTS_TEBLIGAT_TUR],
        )
        .map_err(hata)?
        .iter()
        .map(|s| {
            let aciklama: String = s.get(2);
            json!({"evrak_no": s.get::<_, i32>(0), "tur": s.get::<_, String>(1), "muhatap": teb::tebligat_muhatabi(&aciklama).0,
                   "aciklama": aciklama, "evrak_tarihi": s.get::<_, Option<String>>(3), "neden": s.get::<_, String>(4)})
        })
        .collect();
    // Elle bağlanabilen mazbata evrakları ve bağları (sağ tık menüsü).
    let elle: HashMap<i32, i32> = crate::icra_kayit::elle_mazbata_baglari(c, dosya)?.into_iter().map(|(t, m)| (m, t)).collect();
    let turler: Vec<String> = BAGLANABILIR_MAZBATALAR.iter().map(|t| t.to_string()).collect();
    let mazbatalar: Vec<Value> = c
        .query(
            "SELECT e.birim_evrak_no, e.evrak_turu, e.aciklama, to_char(e.evrak_tarihi, 'DD/MM/YYYY'), to_char(mb.teblig_tarihi, 'DD/MM/YYYY'),
                    COALESCE(mb.iade, false)
               FROM evrak e LEFT JOIN tebligat_mazbata_bagi mb ON mb.dosya_id = e.dosya_id AND mb.mazbata_evrak_no = e.birim_evrak_no
              WHERE e.dosya_id = $1 AND e.evrak_turu = ANY($2) ORDER BY e.evrak_tarihi DESC NULLS LAST, e.birim_evrak_no DESC",
            &[&dosya, &turler],
        )
        .map_err(hata)?
        .iter()
        .map(|s| {
            let no: i32 = s.get(0);
            json!({"evrak_no": no, "tur": s.get::<_, String>(1), "aciklama": s.get::<_, String>(2),
                   "evrak_tarihi": s.get::<_, Option<String>>(3), "elle_tebligat": elle.get(&no),
                   "teblig_tarihi": s.get::<_, Option<String>>(4), "iade": s.get::<_, bool>(5)})
        })
        .collect();
    let elle_tebligatlar: std::collections::HashSet<i32> = elle.values().copied().collect();
    for t in tebligatlar.iter_mut() {
        let no = t["evrak_no"].as_i64().unwrap_or(0) as i32;
        t["mazbata_elle"] = json!(elle_tebligatlar.contains(&no));
    }
    Ok(Some(json!({"kunye": kunye, "takip": takip, "taraflar": taraflar, "tebligatlar": tebligatlar, "alinamayan": alinamayan,
                   "mazbatalar": mazbatalar})))
}

/// Dosyanın durum geçmişi, yeniden eskiye.
pub fn gecmis<C: GenericClient>(c: &mut C, dosya: i64) -> Result<Value, String> {
    let satirlar = c
        .query(
            "SELECT to_char(zaman, 'YYYY-MM-DD HH24:MI'), tur, taraf_adi, eski, yeni, olay_tarihi, kaynak, aciklama
               FROM durum_olayi WHERE dosya_id = $1 ORDER BY zaman DESC, id DESC",
            &[&dosya],
        )
        .map_err(hata)?;
    Ok(Value::Array(
        satirlar
            .iter()
            .map(|s| {
                let (tur, kaynak): (String, String) = (s.get(1), s.get(6));
                json!({
                    "zaman": s.get::<_, String>(0), "tur": tur, "tur_etiket": OlayTur::etiket_bul(&tur),
                    "taraf": s.get::<_, String>(2), "eski": s.get::<_, String>(3), "yeni": s.get::<_, String>(4),
                    "olay_tarihi": gun(s.get(5)), "kaynak": kaynak, "kaynak_etiket": OlayKaynak::etiket_bul(&kaynak),
                    "aciklama": s.get::<_, String>(7),
                })
            })
            .collect(),
    ))
}

/// Bir tebligatın PTT hareketleri, sırasıyla.
pub fn ptt_hareketleri<C: GenericClient>(c: &mut C, tebligat: i64) -> Result<Value, String> {
    let satirlar = c
        .query(
            "SELECT to_char(zaman, 'YYYY-MM-DD HH24:MI'), aciklama, yer, islem_detay FROM ptt_hareket
              WHERE tebligat_id = $1 ORDER BY sira",
            &[&tebligat],
        )
        .map_err(hata)?;
    Ok(Value::Array(
        satirlar
            .iter()
            .map(|s| {
                json!({"zaman": s.get::<_, Option<String>>(0), "aciklama": s.get::<_, String>(1),
                       "yer": s.get::<_, String>(2), "detay": s.get::<_, String>(3)})
            })
            .collect(),
    ))
}

// ── Kesinleşme süreleri ─────────────────────────────────────────────────────────────────────────

/// Kesinleşme süreleri ve veritabanındaki icra dosyalarının takip kodu dağılımı (kural girerken
/// hangi kodun kaç dosyada olduğu görülsün); takip türü hiç okunmamış dosya sayısı ayrıca.
pub fn kurallar<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let adlar = TakipAdlari::oku(c)?;
    let adli = |v: &mut Value, turu: &str, yolu: &str, sekli: &str| {
        let sekli_adi = if sekli.is_empty() { String::new() } else { adlar.ad(3, turu, yolu, sekli) };
        v["turu_ad"] = json!(if turu.is_empty() { String::new() } else { adlar.ad(1, turu, "", "") });
        v["yolu_ad"] = json!(if yolu.is_empty() { String::new() } else { adlar.ad(2, turu, yolu, "") });
        v["ornek_no"] = json!(crate::icra_kayit::ornek_no(&sekli_adi));
        v["sekli_ad"] = json!(sekli_adi);
    };
    let kurallar = veri::kesinlesme_kurallari(c)?;
    let dagilim: Vec<Value> = c
        .query(
            "SELECT i.takibin_turu, i.takibin_yolu, i.takibin_sekli, count(*),
                    (SELECT b.ad || ' ' || d2.dosya_no FROM dosya d2 JOIN birim b ON b.id = d2.birim_id WHERE d2.id = min(d.id))
               FROM icra_takip_detay i JOIN dosya d ON d.id = i.dosya_id WHERE d.yargi_turu = 2 AND d.tur_kod <> 1
              GROUP BY 1, 2, 3 ORDER BY 4 DESC",
            &[],
        )
        .map_err(hata)?
        .iter()
        .map(|s| {
            let (turu, yolu, sekli): (String, String, String) = (s.get(0), s.get(1), s.get(2));
            let mut v = json!({"turu": turu, "yolu": yolu, "sekli": sekli, "adet": s.get::<_, i64>(3), "ornek": s.get::<_, Option<String>>(4)});
            adli(&mut v, &turu, &yolu, &sekli);
            v
        })
        .collect();
    let liste_zamani: Option<String> = c
        .query_one("SELECT to_char(max(guncelleme), 'YYYY-MM-DD HH24:MI') FROM takip_turu_listesi", &[])
        .map_err(hata)?
        .get(0);
    let bilinmeyen: i64 = c
        .query_one(
            "SELECT count(*) FROM dosya d WHERE d.yargi_turu = 2 AND d.tur_kod <> 1
                AND NOT EXISTS (SELECT 1 FROM icra_takip_detay i WHERE i.dosya_id = d.id)",
            &[],
        )
        .map_err(hata)?
        .get(0);
    // Her kurala, ona düşen dosya sayısı (en özel eşleşme; takip türü okunmamış dosyalar varsayılana düşer).
    let mut adet: HashMap<i64, i64> = HashMap::new();
    for x in &dagilim {
        let kod = |a: &str| x[a].as_str().unwrap_or("").to_string();
        if let Some(k) = veri::kesinlesme_kurali_sec(&kurallar, &kod("turu"), &kod("yolu"), &kod("sekli")) {
            *adet.entry(k.id).or_default() += x["adet"].as_i64().unwrap_or(0);
        }
    }
    if let Some(k) = veri::kesinlesme_kurali_sec(&kurallar, "", "", "") {
        *adet.entry(k.id).or_default() += bilinmeyen;
    }
    let liste: Vec<Value> = kurallar
        .iter()
        .map(|k| {
            let hazir = veri::varsayilan_kural(&k.takibin_turu, &k.takibin_yolu, &k.takibin_sekli);
            let mut v = json!({"id": k.id, "takibin_turu": k.takibin_turu, "takibin_yolu": k.takibin_yolu, "takibin_sekli": k.takibin_sekli,
                   "ad": k.ad, "gun": k.kesinlesme_suresi_gun, "itiraz_gun": k.itiraz_gun, "itiraz_durdurur": k.itiraz_durdurur,
                   "dayanak": k.dayanak, "aktif": k.aktif, "aciklama": k.aciklama, "elle_degisti": k.elle_degisti,
                   "adet": adet.get(&k.id).copied().unwrap_or(0),
                   "varsayilan": hazir.map(|h| json!({"ad": h.ad, "gun": h.kesinlesme, "itiraz_gun": h.itiraz,
                                                       "itiraz_durdurur": h.itiraz_durdurur, "dayanak": h.dayanak}))});
            adli(&mut v, &k.takibin_turu, &k.takibin_yolu, &k.takibin_sekli);
            v
        })
        .collect();
    Ok(json!({"kurallar": liste, "dagilim": dagilim, "takip_turu_bilinmeyen": bilinmeyen, "agac": takip_agaci(c, &adlar)?,
              "liste_zamani": liste_zamani}))
}

/// Takip türü / yolu / şekli adları: UYAP takip açılış listesi (`takip_turu_listesi`), yoksa dosyaların ayrıntısında
/// görülen ad. Anahtar: (kademe, tür, yol, şekil) — kademe 1'de yol ve şekil, 2'de şekil boştur.
pub struct TakipAdlari(HashMap<(i16, String, String, String), String>);

impl TakipAdlari {
    pub fn oku<C: GenericClient>(c: &mut C) -> Result<Self, String> {
        let mut m: HashMap<(i16, String, String, String), String> = HashMap::new();
        // Önce dosyalarda görülen adlar, sonra UYAP listesi (liste üstüne yazar).
        for s in c
            .query(
                "SELECT takibin_turu, takibin_yolu, takibin_sekli, max(takibin_turu_aciklama), max(takibin_yolu_aciklama),
                        max(takibin_sekli_aciklama)
                   FROM icra_takip_detay WHERE takibin_turu <> '' GROUP BY 1, 2, 3",
                &[],
            )
            .map_err(hata)?
        {
            let (turu, yolu, sekli): (String, String, String) = (s.get(0), s.get(1), s.get(2));
            let (a1, a2, a3): (String, String, String) = (s.get(3), s.get(4), s.get(5));
            for (anahtar, ad) in [
                ((1, turu.clone(), String::new(), String::new()), a1),
                ((2, turu.clone(), yolu.clone(), String::new()), a2),
                ((3, turu.clone(), yolu.clone(), sekli.clone()), a3),
            ] {
                if !ad.is_empty() {
                    m.insert(anahtar, ad);
                }
            }
        }
        for s in c.query("SELECT kademe, takibin_turu, takibin_yolu, takibin_sekli, ad FROM takip_turu_listesi WHERE ad <> ''", &[]).map_err(hata)? {
            m.insert((s.get(0), s.get(1), s.get(2), s.get(3)), s.get(4));
        }
        Ok(Self(m))
    }

    /// Adı; bilinmiyorsa boş.
    pub fn ad(&self, kademe: i16, turu: &str, yolu: &str, sekli: &str) -> String {
        let (y, s) = match kademe {
            1 => ("", ""),
            2 => (yolu, ""),
            _ => (yolu, sekli),
        };
        self.0.get(&(kademe, turu.to_string(), y.to_string(), s.to_string())).cloned().unwrap_or_default()
    }
}

/// Kodları sayıya göre sırala (sayı olmayanlar sonda, metin sırasıyla).
fn kod_sirasi(a: &str, b: &str) -> std::cmp::Ordering {
    match (a.parse::<i64>(), b.parse::<i64>()) {
        (Ok(x), Ok(y)) => x.cmp(&y),
        (Ok(_), Err(_)) => std::cmp::Ordering::Less,
        (Err(_), Ok(_)) => std::cmp::Ordering::Greater,
        _ => a.cmp(b),
    }
}

/// Kesinleşme süresi seçimi için takip türü ağacı: tür → yollar → şekiller, adları ve dosya sayılarıyla. UYAP
/// listesindeki bütün seçenekler ve dosyalarda görülen (listede olmayan) kodlar birlikte.
fn takip_agaci<C: GenericClient>(c: &mut C, adlar: &TakipAdlari) -> Result<Value, String> {
    // tür → yol → şekil → dosya sayısı
    let mut agac: BTreeMap<String, BTreeMap<String, BTreeMap<String, i64>>> = BTreeMap::new();
    for s in c.query("SELECT kademe, takibin_turu, takibin_yolu, takibin_sekli FROM takip_turu_listesi", &[]).map_err(hata)? {
        let (kademe, turu, yolu, sekli): (i16, String, String, String) = (s.get(0), s.get(1), s.get(2), s.get(3));
        let t = agac.entry(turu).or_default();
        if kademe >= 2 {
            let y = t.entry(yolu).or_default();
            if kademe == 3 {
                y.entry(sekli).or_default();
            }
        }
    }
    for s in c
        .query(
            "SELECT i.takibin_turu, i.takibin_yolu, i.takibin_sekli, count(*) FROM icra_takip_detay i JOIN dosya d ON d.id = i.dosya_id
              WHERE d.yargi_turu = 2 AND d.tur_kod <> 1 AND i.takibin_turu <> '' GROUP BY 1, 2, 3",
            &[],
        )
        .map_err(hata)?
    {
        let (turu, yolu, sekli, n): (String, String, String, i64) = (s.get(0), s.get(1), s.get(2), s.get(3));
        let y = agac.entry(turu).or_default().entry(yolu.clone()).or_default();
        if !yolu.is_empty() {
            *y.entry(sekli).or_default() += n;
        }
    }
    let sirali = |m: Vec<String>| {
        let mut m = m;
        m.sort_by(|a, b| kod_sirasi(a, b));
        m
    };
    let mut out = Vec::new();
    for turu in sirali(agac.keys().cloned().collect()) {
        let yollar_m = &agac[&turu];
        let mut yollar = Vec::new();
        let mut tur_adet = 0;
        for yolu in sirali(yollar_m.keys().filter(|y| !y.is_empty()).cloned().collect()) {
            let sekiller_m = &yollar_m[&yolu];
            let mut yol_adet = 0;
            let sekiller: Vec<Value> = sirali(sekiller_m.keys().filter(|x| !x.is_empty()).cloned().collect())
                .into_iter()
                .map(|sekli| {
                    let n = sekiller_m[&sekli];
                    yol_adet += n;
                    let ad = adlar.ad(3, &turu, &yolu, &sekli);
                    json!({"kod": sekli, "ad": ad, "ornek_no": crate::icra_kayit::ornek_no(&ad), "adet": n})
                })
                .collect();
            tur_adet += yol_adet;
            yollar.push(json!({"kod": yolu, "ad": adlar.ad(2, &turu, &yolu, ""), "adet": yol_adet, "sekiller": sekiller}));
        }
        out.push(json!({"kod": turu, "ad": adlar.ad(1, &turu, "", ""), "adet": tur_adet, "yollar": yollar}));
    }
    Ok(Value::Array(out))
}

/// Kesinleşme kuralının kullanıcıdan gelen alanları.
#[derive(Debug, Default, Clone)]
pub struct KuralGirdisi {
    pub id: Option<i64>,
    pub turu: String,
    pub yolu: String,
    pub sekli: String,
    pub ad: String,
    /// Kesinleşme süresi; boş: bu türde kesinleşme yok.
    pub gun: Option<i64>,
    /// İtiraz / başvuru süresi (bilgi).
    pub itiraz_gun: Option<i64>,
    pub itiraz_durdurur: bool,
    pub dayanak: String,
    pub aktif: bool,
    pub aciklama: String,
}

impl KuralGirdisi {
    fn oku(g: &Value) -> Self {
        let metin = |a: &str| teb::metin(g, a);
        let evet = |a: &str, yoksa: bool| g.get(a).and_then(Value::as_bool).unwrap_or(yoksa);
        Self {
            id: teb::tam(g, "id"),
            turu: metin("takibin_turu"),
            yolu: metin("takibin_yolu"),
            sekli: metin("takibin_sekli"),
            ad: metin("ad"),
            gun: teb::tam(g, "gun"),
            itiraz_gun: teb::tam(g, "itiraz_gun"),
            itiraz_durdurur: evet("itiraz_durdurur", true),
            dayanak: metin("dayanak"),
            aktif: evet("aktif", true),
            aciklama: metin("aciklama"),
        }
    }
}

/// Bu türde kesinleşme yok (kural süresi boş): dosya panelinde gösterilir.
pub const TUR_KESINLESME_YOK: &str = "Bu takip türünde kesinleşme yok";

fn gun_dogrula(gun: Option<i64>, ne: &str) -> Result<Option<i16>, String> {
    match gun {
        Some(g) if !(1..=365).contains(&g) => Err(format!("{ne} 1–365 gün arasında olmalı.")),
        Some(g) => Ok(Some(g as i16)),
        None => Ok(None),
    }
}

/// Süre ekler ya da günceller. `gun` boşsa o türde kesinleşme hesaplanmaz. Aynı takip kodu için
/// ikinci kural açılmaz. Değerler hazır kuraldan farklıysa `elle_degisti` işaretlenir (açılışta
/// varsayılan yazılmaz); hazır kuralı olmayan kod her zaman elle sayılır. Döner: kuralın kimliği.
pub fn kural_kaydet<C: GenericClient>(c: &mut C, k: &KuralGirdisi) -> Result<i64, String> {
    let (id, turu, yolu, sekli, aktif, aciklama) = (k.id, k.turu.as_str(), k.yolu.as_str(), k.sekli.as_str(), k.aktif, k.aciklama.as_str());
    let (turu, yolu, sekli) = (turu.trim(), yolu.trim(), sekli.trim());
    if [turu, yolu, sekli].iter().any(|k| k.chars().count() > 8) {
        return Err("Takip kodu en çok 8 karakter olabilir.".into());
    }
    // Kodlar yalnız üstündekiyle birlikte anlamlıdır (şekil "0" ilamsızda Örnek 7, ilamlıda Örnek 4-5).
    if (turu.is_empty() && !yolu.is_empty()) || (yolu.is_empty() && !sekli.is_empty()) {
        return Err("Takip yolu için önce takip türü, takip şekli için önce takip yolu seçilmeli.".into());
    }
    let gun = gun_dogrula(k.gun, "Kesinleşme süresi")?;
    let itiraz_gun = gun_dogrula(k.itiraz_gun, "İtiraz süresi")?;
    if let (Some(kes), Some(it)) = (gun, itiraz_gun) {
        if it > kes {
            return Err("Kesinleşme süresi itiraz süresinden kısa olamaz (itiraz ve ödeme sürelerinden uzun olanı yazılır).".into());
        }
    }
    let dayanak = veri::kirp(k.dayanak.trim(), 200);
    let cakisan = c
        .query_opt(
            "SELECT 1 FROM kesinlesme_kurali WHERE takibin_turu = $1 AND takibin_yolu = $2 AND takibin_sekli = $3
                AND ($4::bigint IS NULL OR id <> $4)",
            &[&turu, &yolu, &sekli, &id],
        )
        .map_err(hata)?;
    if cakisan.is_some() {
        return Err("Bu takip kodu için zaten bir süre var; onu düzenleyin.".into());
    }
    let ad = veri::kirp(k.ad.trim(), 160);
    let elle = !veri::varsayilan_kural(turu, yolu, sekli)
        .is_some_and(|h| aktif && h.ayni_mi(&ad, gun, itiraz_gun, k.itiraz_durdurur, &dayanak));
    match id {
        Some(id) => {
            let n = c
                .execute(
                    "UPDATE kesinlesme_kurali SET takibin_turu = $2, takibin_yolu = $3, takibin_sekli = $4, ad = $5,
                            itiraz_suresi_gun = $6, aktif = $7, aciklama = $8, itiraz_gun = $9, itiraz_durdurur = $10,
                            dayanak = $11, elle_degisti = $12, guncelleme = now() WHERE id = $1",
                    &[&id, &turu, &yolu, &sekli, &ad, &gun, &aktif, &aciklama, &itiraz_gun, &k.itiraz_durdurur, &dayanak, &elle],
                )
                .map_err(hata)?;
            if n == 0 { Err("Kayıt bulunamadı.".into()) } else { Ok(id) }
        }
        None => Ok(c
            .query_one(
                "INSERT INTO kesinlesme_kurali (takibin_turu, takibin_yolu, takibin_sekli, ad, itiraz_suresi_gun, aktif, aciklama,
                                                itiraz_gun, itiraz_durdurur, dayanak, elle_degisti)
                 VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11) RETURNING id",
                &[&turu, &yolu, &sekli, &ad, &gun, &aktif, &aciklama, &itiraz_gun, &k.itiraz_durdurur, &dayanak, &elle],
            )
            .map_err(hata)?
            .get(0)),
    }
}

/// Kuralın takip kodları.
fn kural_kodlari<C: GenericClient>(c: &mut C, id: i64) -> Result<(String, String, String), String> {
    c.query_opt("SELECT takibin_turu, takibin_yolu, takibin_sekli FROM kesinlesme_kurali WHERE id = $1", &[&id])
        .map_err(hata)?
        .map(|s| (s.get(0), s.get(1), s.get(2)))
        .ok_or_else(|| "Kayıt bulunamadı.".to_string())
}

/// Hazır kurallar silinmez (açılışta geri gelirdi): süre boş bırakılır ya da varsayılana döndürülür.
pub fn kural_sil<C: GenericClient>(c: &mut C, id: i64) -> Result<(), String> {
    let (t, y, s) = kural_kodlari(c, id)?;
    if veri::varsayilan_kural(&t, &y, &s).is_some() {
        return Err("Bu hazır bir kural, silinemez. Kesinleşme olmasın istiyorsanız süreyi boş bırakın ya da varsayılana döndürün.".into());
    }
    c.execute("DELETE FROM kesinlesme_kurali WHERE id = $1", &[&id]).map_err(hata)?;
    Ok(())
}

/// Hazır kuralı programdaki varsayılan değerlerine döndürür.
pub fn kural_varsayilana<C: GenericClient>(c: &mut C, id: i64) -> Result<(), String> {
    let (t, y, s) = kural_kodlari(c, id)?;
    let hazir = veri::varsayilan_kural(&t, &y, &s).ok_or("Bu kuralın hazır bir varsayılanı yok.")?;
    veri::varsayilana_dondur(c, id, hazir)
}

/// Program açılışında: tebligatları sabit gruplara taşır (eski ham türler, muhatap); değişen varsa bütün borçlular
/// yeniden hesaplanır (tür kesinleşmeyi etkiler: ör. "4-5 örnek icra emri" artık ödeme emri). Döner: değişen kayıt.
pub fn tebligat_gruplarini_uygula<C: GenericClient>(c: &mut C, bugun: NaiveDate, log: &dyn Fn(&str)) -> Result<usize, String> {
    let n = {
        let mut tx = c.transaction().map_err(hata)?;
        let n = durum::tebligat_alanlarini_duzelt(&mut tx, None)?;
        tx.commit().map_err(hata)?;
        n
    };
    if n > 0 {
        log(&format!("[VERİTABANI] Tebligat türleri gruplandı ({n} kayıt); borçlular yeniden hesaplanıyor."));
        durum::durumlari_guncelle(c, None, bugun, log)?;
    }
    Ok(n)
}

/// Haciz ihbarnamesinin 89 sırasını kullanıcı girer (belgede yazmıyorsa; tahmin yok). `None`: bilinmiyor.
pub fn haciz_sirasi_ata<C: GenericClient>(c: &mut C, tebligat: i64, sira: Option<i64>) -> Result<(), String> {
    let sira = match sira {
        Some(s @ 1..=3) => Some(s as i16),
        Some(_) => return Err("89 sırası 1, 2 ya da 3 olmalı.".into()),
        None => None,
    };
    let n = c
        .execute("UPDATE tebligat_barkod SET haciz_sirasi = $2::smallint, haciz_sirasi_elle = ($2::smallint IS NOT NULL) WHERE id = $1", &[&tebligat, &sira])
        .map_err(hata)?;
    if n == 0 { Err("Tebligat bulunamadı.".into()) } else { Ok(()) }
}

/// Program açılışında: hazır kesinleşme kurallarını yazar (elle değiştirilene dokunmaz) ve bir şey değiştiyse
/// bütün borçluları yeniden hesaplar. Döner: değişen kural sayısı.
pub fn varsayilan_kurallari_uygula<C: GenericClient>(c: &mut C, bugun: NaiveDate, log: &dyn Fn(&str)) -> Result<usize, String> {
    let n = {
        let mut tx = c.transaction().map_err(hata)?;
        let n = veri::varsayilan_kurallari_yaz(&mut tx)?;
        tx.commit().map_err(hata)?;
        n
    };
    if n > 0 {
        log(&format!("[VERİTABANI] Hazır kesinleşme kuralları yazıldı ({n} kural); borçlular yeniden hesaplanıyor."));
        durum::durumlari_guncelle(c, None, bugun, log)?;
    }
    Ok(n)
}

// ── Resmî tatiller ──────────────────────────────────────────────────────────────────────────────

pub fn tatiller<C: GenericClient>(c: &mut C) -> Result<Value, String> {
    let satirlar = c.query("SELECT tarih, aciklama FROM resmi_tatil ORDER BY tarih", &[]).map_err(hata)?;
    Ok(Value::Array(satirlar.iter().map(|s| json!({"tarih": gun(s.get(0)), "aciklama": s.get::<_, String>(1)})).collect()))
}

pub fn tatil_kaydet<C: GenericClient>(c: &mut C, tarih: NaiveDate, aciklama: &str) -> Result<(), String> {
    c.execute(
        "INSERT INTO resmi_tatil (tarih, aciklama) VALUES ($1, $2) ON CONFLICT (tarih) DO UPDATE SET aciklama = EXCLUDED.aciklama",
        &[&tarih, &veri::kirp(aciklama.trim(), 120)],
    )
    .map_err(hata)?;
    Ok(())
}

pub fn tatil_sil<C: GenericClient>(c: &mut C, tarih: NaiveDate) -> Result<(), String> {
    c.execute("DELETE FROM resmi_tatil WHERE tarih = $1", &[&tarih]).map_err(hata)?;
    Ok(())
}

// ── E-tebliğ mazbatası (dosya içinden elle) ─────────────────────────────────────────────────────

/// Görüntüleyicide açık "Kapalı E-Tebliğ Mazbatası"nın yazı katmanından okunanlar. Evrak listesinde bu belgenin
/// açıklaması YOK (barkod yalnız belgenin içinde; canlı 20.11.2026, İzmir 7. İcra 2021/15056).
#[derive(Debug, Default, PartialEq, Eq)]
pub struct EMazbata {
    pub barkod: Option<String>,
    /// "UETS Hesap Sahibi: X" (yoksa "Üçüncü Şahıs X" / "Borçlu X" satırı).
    pub hesap_sahibi: String,
    /// İlk UETS olayının günü (tebligatın hesabına konulduğu gün = tebligat evrakının tarihi).
    pub ilk_olay: Option<NaiveDate>,
    /// Son olay: gün ve metni ("Tebligat, alıcının hesabına … okundu sayıldı.").
    pub son_olay: Option<(NaiveDate, String)>,
}

pub fn e_mazbata_coz(satirlar: &[String]) -> EMazbata {
    static TARIH: std::sync::OnceLock<regex::Regex> = std::sync::OnceLock::new();
    let tarih_re = TARIH.get_or_init(|| regex::Regex::new(r"^(\d{2})/(\d{2})/(\d{4})(\s+\d{2}:\d{2})?$").unwrap());
    let mut m = EMazbata::default();
    let satirlar: Vec<String> = satirlar.iter().map(|x| x.split_whitespace().collect::<Vec<_>>().join(" ")).filter(|x| !x.is_empty() && x != ":").collect();
    let mut olaylar: Vec<(NaiveDate, String)> = Vec::new();
    let mut i = 0;
    while i < satirlar.len() {
        let t = &satirlar[i];
        if m.barkod.is_none() {
            if let Some(b) = t.strip_prefix('*').and_then(|x| x.strip_suffix('*')).map(|x| x.replace(' ', "")) {
                if b.len() == 13 && b.chars().all(|c| c.is_ascii_digit()) {
                    m.barkod = Some(b);
                }
            }
        }
        if let Some((_, ad)) = t.split_once("Hesap Sahibi:") {
            m.hesap_sahibi = ad.trim().to_string();
        } else if m.hesap_sahibi.is_empty() {
            for on in ["Üçüncü Şahıs ", "Borçlu ", "BORÇLU "] {
                if let Some(ad) = t.strip_prefix(on) {
                    m.hesap_sahibi = ad.trim().to_string();
                }
            }
        }
        if let Some(c) = tarih_re.captures(t) {
            if let Some(g) = NaiveDate::from_ymd_opt(c[3].parse().unwrap_or(0), c[2].parse().unwrap_or(0), c[1].parse().unwrap_or(0)) {
                // Olay metni: sonraki tarih satırına ya da başlığa kadar
                let mut metin = Vec::new();
                let mut j = i + 1;
                while j < satirlar.len() && !tarih_re.is_match(&satirlar[j]) && !satirlar[j].starts_with("E-TEBLİĞ") && metin.len() < 4 {
                    metin.push(satirlar[j].clone());
                    j += 1;
                }
                olaylar.push((g, metin.join(" ")));
                i = j;
                continue;
            }
        }
        i += 1;
    }
    m.ilk_olay = olaylar.first().map(|o| o.0);
    m.son_olay = olaylar.pop();
    m
}

/// Elle bağlanabilen (fiziki) mazbata evrak türleri.
pub const BAGLANABILIR_MAZBATALAR: [&str; 3] = [teb::TEBLIG_MAZBATASI_TUR, teb::MTS_TEBLIG_MAZBATASI_TUR, teb::KAPALI_TEBLIG_MAZBATASI_TUR];

/// Mazbatayı (evrak no) tebligata (evrak no) elle bağlar; ikisinin eski bağları düşer. `mazbata` None: tebligatın elle
/// bağı kaldırılır (otomatik eşleşmeye döner). Sonra dosyanın mazbata eşleşmesi ve durumları yeniden kurulur.
pub fn mazbata_bagla<C: GenericClient>(c: &mut C, dosya: i64, tebligat: i32, mazbata: Option<i32>, bugun: NaiveDate) -> Result<Value, String> {
    mazbata_bagla_tarihli(c, dosya, tebligat, mazbata, None, bugun)
}

/// [`mazbata_bagla`] + mazbatadaki tebliğ tarihi (`teblig_tarihi`): PTT'de tebliğ günü olmayan (eski, silinmiş barkod)
/// tebligatta kesinleşme bu günden hesaplanır. Bağ kaldırılırken yok sayılır.
pub fn mazbata_bagla_tarihli<C: GenericClient>(
    c: &mut C,
    dosya: i64,
    tebligat: i32,
    mazbata: Option<i32>,
    teblig_tarihi: Option<NaiveDate>,
    bugun: NaiveDate,
) -> Result<Value, String> {
    mazbata_bagla_sonuclu(c, dosya, tebligat, mazbata, teblig_tarihi, false, bugun)
}

/// [`mazbata_bagla_tarihli`] + mazbatanın sonucu: `iade` = mazbata "tebliğ edilemedi" döndü (26.11.2026). Tebligat İade
/// sayılır, kesinleşme başlamaz; `tarih` o zaman isteğe bağlı iade günüdür (iade dönen tebligatın tebliğ tarihi olmaz).
pub fn mazbata_bagla_sonuclu<C: GenericClient>(
    c: &mut C,
    dosya: i64,
    tebligat: i32,
    mazbata: Option<i32>,
    teblig_tarihi: Option<NaiveDate>,
    iade: bool,
    bugun: NaiveDate,
) -> Result<Value, String> {
    if teblig_tarihi.is_some_and(|t| t > bugun) {
        return Err(if iade { "İade tarihi bugünden sonra olamaz." } else { "Tebliğ tarihi bugünden sonra olamaz." }.into());
    }
    let fiziki: Option<bool> = c
        .query_opt("SELECT elektronik_tebligat FROM tebligat_barkod WHERE dosya_id = $1 AND birim_evrak_no = $2", &[&dosya, &tebligat])
        .map_err(hata)?
        .map(|s| !s.get::<_, bool>(0));
    match fiziki {
        None => return Err("Tebligat bu dosyada bulunamadı.".into()),
        Some(false) if mazbata.is_some() => return Err("E-tebligata fiziki mazbata bağlanmaz.".into()),
        _ => {}
    }
    let mut tx = c.transaction().map_err(hata)?;
    tx.execute("DELETE FROM tebligat_mazbata_bagi WHERE dosya_id = $1 AND tebligat_evrak_no = $2", &[&dosya, &tebligat]).map_err(hata)?;
    if let Some(mz) = mazbata {
        let turler: Vec<String> = BAGLANABILIR_MAZBATALAR.iter().map(|t| t.to_string()).collect();
        let var = tx
            .query_opt("SELECT 1 FROM evrak WHERE dosya_id = $1 AND birim_evrak_no = $2 AND evrak_turu = ANY($3)", &[&dosya, &mz, &turler])
            .map_err(hata)?
            .is_some();
        if !var {
            return Err("Mazbata evrakı bu dosyada bulunamadı.".into());
        }
        tx.execute("DELETE FROM tebligat_mazbata_bagi WHERE dosya_id = $1 AND mazbata_evrak_no = $2", &[&dosya, &mz]).map_err(hata)?;
        tx.execute(
            "INSERT INTO tebligat_mazbata_bagi (dosya_id, tebligat_evrak_no, mazbata_evrak_no, teblig_tarihi, iade) VALUES ($1, $2, $3, $4, $5)",
            &[&dosya, &tebligat, &mz, &teblig_tarihi, &iade],
        )
        .map_err(hata)?;
    }
    tx.commit().map_err(hata)?;
    let degisen = crate::icra_tarama::mazbatalari_yeniden_bagla(c, dosya, bugun)?;
    Ok(json!({ "degisen": degisen }))
}

/// UYAP dosya penceresinde (evrak ağacı / belge görüntüleyici) mazbataya sağ tık: mazbata evrakını (UYAP'ın evrak
/// nesnesi: birimEvrakNo, tur, aciklama, onaylandigiTarih) büro veritabanına yazar — yeni taranan mazbatayı tarama
/// henüz görmemiş olabilir — ve bağlanabilecek PTT tebligatlarını döner. Bağın kendisi [`mazbata_bagla`] ile kurulur.
pub fn mazbata_bag_secenekleri<C: GenericClient>(c: &mut C, dosya: i64, evrak: &Value) -> Result<Value, String> {
    let tur = teb::metin(evrak, "tur");
    if !BAGLANABILIR_MAZBATALAR.contains(&tur.as_str()) {
        return Err(format!("\"{tur}\" tebligata elle bağlanan bir mazbata türü değil."));
    }
    let no = crate::icra_kayit::birim_evrak_no(evrak).ok_or("Mazbatanın evrak numarası okunamadı.")?;
    // Yalnız yoksa eklenir: ağaçtaki evrak nesnesi açıklama taşımayabilir, taramanın yazdığı açıklama (barkod) ezilmez.
    let tarih = evrak.get("onaylandigiTarih").and_then(crate::icra_veri::tarih::coz);
    c.execute(
        "INSERT INTO evrak (dosya_id, birim_evrak_no, evrak_turu, aciklama, evrak_tarihi) VALUES ($1, $2, $3, $4, $5::timestamp)
         ON CONFLICT ON CONSTRAINT uq_dosya_evrak DO NOTHING",
        &[&dosya, &no, &tur, &crate::icra_veri::kirp(&teb::metin(evrak, "aciklama"), 500), &tarih],
    )
    .map_err(hata)?;
    let v = dosya_ayrintisi(c, dosya)?.ok_or("Dosya bulunamadı.")?;
    let mazbata = v["mazbatalar"].as_array().and_then(|m| m.iter().find(|m| m["evrak_no"].as_i64() == Some(no as i64))).cloned();
    let tebligatlar: Vec<Value> = v["tebligatlar"].as_array().map(|t| t.iter().filter(|t| t["elektronik"] != json!(true)).cloned().collect()).unwrap_or_default();
    Ok(json!({"dosya": dosya, "mazbata": mazbata.ok_or("Mazbata evrakı kaydedilemedi.")?, "tebligatlar": tebligatlar}))
}

/// Mazbatayı dosyanın bir tebligatına işler (UYAP'a istek yok). Eşleşme: (1) barkod; (2) barkod tutmazsa ilk UETS olayı
/// günü = tebligat evrak günü olan ve muhatabı hesap sahibiyle uyuşan TEK e-tebligat; (3) yoksa `secilen` (kullanıcı
/// adaylardan seçer; tahmin yok). Döner: işlendiyse tebligat bilgisi, değilse aday listesi.
pub fn e_mazbata_isle<C: GenericClient>(
    c: &mut C,
    dosya: i64,
    belge: &str,
    satirlar: &[String],
    secilen: Option<i64>,
    bugun: NaiveDate,
) -> Result<Value, String> {
    let m = e_mazbata_coz(satirlar);
    let adaylar: Vec<(i64, i32, String, String, String, Option<NaiveDate>, bool)> = c
        .query(
            "SELECT id, birim_evrak_no, tebligat_turu, evrak_aciklama, barkod, evrak_gunu, elektronik_tebligat
               FROM tebligat_barkod WHERE dosya_id = $1 ORDER BY evrak_gunu DESC NULLS LAST, birim_evrak_no DESC",
            &[&dosya],
        )
        .map_err(hata)?
        .iter()
        .map(|s| (s.get(0), s.get(1), s.get(2), s.get(3), s.get(4), s.get(5), s.get(6)))
        .collect();
    if adaylar.is_empty() {
        return Err("Dosyada kayıtlı tebligat yok. Önce \"Kapalı Tebligat\" belgesini dosya tebligatlarına kaydedin.".into());
    }
    let muhatap_uyar = |aciklama: &str| {
        let sahip = tr_kucuk(&m.hesap_sahibi);
        !sahip.is_empty() && tr_kucuk(&teb::tebligat_muhatabi(aciklama).0).contains(&sahip)
    };
    let (secim, eslesme) = if let Some(id) = secilen {
        (adaylar.iter().find(|a| a.0 == id), "secim")
    } else if let Some(a) = m.barkod.as_ref().and_then(|b| adaylar.iter().find(|a| &a.4 == b)) {
        (Some(a), "barkod")
    } else {
        let uyan: Vec<_> = adaylar.iter().filter(|a| a.6 && m.ilk_olay.is_some() && a.5 == m.ilk_olay && muhatap_uyar(&a.3)).collect();
        if uyan.len() == 1 { (Some(uyan[0]), "muhatap_tarih") } else { (None, "") }
    };
    let Some(t) = secim else {
        // Aday: e-tebligatlar (aynı gün olanlar önde)
        let mut liste: Vec<_> = adaylar.iter().filter(|a| a.6).collect();
        liste.sort_by_key(|a| (a.5 != m.ilk_olay, std::cmp::Reverse(a.5)));
        return Ok(json!({
            "secim_gerekli": true,
            "neden": match &m.barkod {
                Some(b) => format!("Mazbatadaki barkod ({b}) dosyadaki tebligatlarla uyuşmadı; muhatap ve tarihle de tek bir tebligat bulunamadı."),
                None => "Mazbatada barkod okunamadı.".to_string(),
            },
            "mazbata": {"barkod": m.barkod, "hesap_sahibi": m.hesap_sahibi, "ilk_olay": gun(m.ilk_olay)},
            "adaylar": liste.iter().take(20).map(|a| json!({"id": a.0, "evrak_no": a.1, "tur": a.2, "muhatap": teb::tebligat_muhatabi(&a.3).0,
                                                         "barkod": a.4, "evrak_tarihi": gun(a.5)})).collect::<Vec<_>>(),
        }));
    };
    // Açıklamada tebligatın KENDİ barkodu durur (hesap mazbatayı barkodla tanır); farklıysa mazbatanınki de yazılır.
    let son = m.son_olay.as_ref().map(|(g, x)| format!(" - {}: {x}", g.format("%d/%m/%Y"))).unwrap_or_default();
    let farkli = m.barkod.as_ref().filter(|b| **b != t.4).map(|b| format!(" (mazbatadaki barkod {b})")).unwrap_or_default();
    let aciklama = veri::kirp(&format!("{} - Barkod Numarası: {}{farkli}{son}", belge.trim(), t.4), 500);
    c.execute(
        "UPDATE tebligat_barkod SET tebligat_mazbatasi_var = true, tebligat_mazbatasi_aciklama = $2 WHERE id = $1",
        &[&t.0, &aciklama],
    )
    .map_err(hata)?;
    let s = durum::durumlari_guncelle(c, Some(dosya), bugun, &|_| {})?;
    Ok(json!({
        "islendi": true, "eslesme": eslesme, "guncellenen": s.guncellenen,
        "tebligat": {"id": t.0, "evrak_no": t.1, "tur": t.2, "muhatap": teb::tebligat_muhatabi(&t.3).0, "barkod": t.4,
                     "evrak_tarihi": gun(t.5)},
        "mazbata": {"barkod": m.barkod, "hesap_sahibi": m.hesap_sahibi, "son_olay": m.son_olay.as_ref().map(|(g, x)| json!({"tarih": gun(Some(*g)), "metin": x}))},
    }))
}

/// Kart künyesinden (UYAP birim kimliği + dosya no + tür kodu) veritabanındaki icra dosyası.
pub fn kunyeden_dosya<C: GenericClient>(c: &mut C, birim_id: &str, dosya_no: &str, tur_kod: i32) -> Result<i64, String> {
    c.query_opt(
        "SELECT d.id FROM dosya d JOIN birim b ON b.id = d.birim_id
          WHERE b.birim_id = $1 AND d.dosya_no = $2 AND d.yargi_turu = 2 ORDER BY (d.tur_kod = $3) DESC, d.id DESC LIMIT 1",
        &[&birim_id, &dosya_no.trim(), &tur_kod],
    )
    .map_err(hata)?
    .map(|s| s.get(0))
    .ok_or_else(|| format!("{} büro veritabanında yok. Önce İcra Süreçleri'nden dosya listesini güncelleyin.", dosya_no.trim()))
}

// ── Elle girilenler ─────────────────────────────────────────────────────────────────────────────

fn bagin_dosyasi<C: GenericClient>(c: &mut C, bag: i64) -> Result<i64, String> {
    c.query_opt("SELECT dosya_id FROM dosya_taraf WHERE id = $1 AND rol = 'borclu'", &[&bag])
        .map_err(hata)?
        .map(|s| s.get(0))
        .ok_or_else(|| "Borçlu kaydı bulunamadı.".to_string())
}

/// Elle itiraz işareti (UYAP'tan otomatik anlaşılamıyor). Ardından borçlunun durumu yeniden
/// hesaplanır; değişiklik geçmişe yazılır.
pub fn itiraz_ata<C: GenericClient>(c: &mut C, bag: i64, edildi: bool, tarih: Option<NaiveDate>, bugun: NaiveDate) -> Result<(), String> {
    let dosya = bagin_dosyasi(c, bag)?;
    let tarih = if edildi { tarih } else { None };
    c.execute("UPDATE dosya_taraf SET itiraz_edildi_mi = $2, itiraz_tarihi = $3 WHERE id = $1", &[&bag, &edildi, &tarih]).map_err(hata)?;
    durum::durumlari_guncelle(c, Some(dosya), bugun, &|_| {}).map(|_| ())
}

/// Elle girilen kesinleşme değeri: Konkordato, Vefat, Vasi, Tehir-i İcra (hesap bunları ezmez) ya da boş
/// (yeniden hesaba bırak).
pub fn kesinlesme_elle<C: GenericClient>(c: &mut C, bag: i64, yeni: &str, bugun: NaiveDate) -> Result<(), String> {
    let izinli = [KesinlesmeDurumu::Konkordato.kod(), KesinlesmeDurumu::Vefat.kod(), KesinlesmeDurumu::Vasi.kod(), KesinlesmeDurumu::TehiriIcra.kod(), ""];
    if !izinli.contains(&yeni) {
        return Err("Elle yalnız Konkordato, Vefat, Vasi ya da Tehir-i İcra girilebilir.".into());
    }
    let dosya = bagin_dosyasi(c, bag)?;
    let mut tx = c.transaction().map_err(hata)?;
    let s = tx.query_one("SELECT kesinlesme_durumu, kesinlesme_tarihi FROM dosya_taraf WHERE id = $1 FOR UPDATE", &[&bag]).map_err(hata)?;
    let (eski, eski_t): (String, Option<NaiveDate>) = (s.get(0), s.get(1));
    if !yeni.is_empty() {
        // Konkordato / vefat / vasi elle kesinleşme gününün yerini alır.
        tx.execute("UPDATE dosya_taraf SET kesinlesme_elle_tarihi = NULL WHERE id = $1", &[&bag]).map_err(hata)?;
    }
    if eski != yeni {
        tx.execute("UPDATE dosya_taraf SET kesinlesme_durumu = $2, kesinlesme_tarihi = NULL WHERE id = $1", &[&bag, &yeni]).map_err(hata)?;
        if !yeni.is_empty() {
            durum_olayi_yaz(
                &mut tx,
                &YeniOlay {
                    dosya,
                    dosya_taraf: Some(bag),
                    tur: OlayTur::Kesinlesme,
                    eski: &durum::kesinlesme_metni(&eski, eski_t),
                    yeni: &durum::kesinlesme_metni(yeni, None),
                    olay_tarihi: None,
                    kaynak: OlayKaynak::Elle,
                    aciklama: "",
                },
            )?;
        }
    }
    durum::durumlari_guncelle(&mut tx, Some(dosya), bugun, &|_| {})?;
    tx.commit().map_err(hata)
}

/// Elle kesinleşme günü (kullanıcının UYAP'ta gördüğü). Gün gelmişse Kesinleşti, gelmemişse o güne Kesinleşme
/// Bekliyor; hesap ezmez. `None`: hesaba bırak. Etkili itiraz ya da durdurma varsa gün saklanır ama onlar önce
/// gelir. Dönen: borçlunun kayıttan sonraki kesinleşme metni (arayüz gösterir).
pub fn kesinlesme_tarihi_elle<C: GenericClient>(c: &mut C, bag: i64, gun: Option<NaiveDate>, bugun: NaiveDate) -> Result<String, String> {
    if gun.is_some_and(|g| g > bugun + chrono::Duration::days(400)) {
        return Err("Kesinleşme günü bir yıldan ileri olamaz.".into());
    }
    let dosya = bagin_dosyasi(c, bag)?;
    let mut tx = c.transaction().map_err(hata)?;
    let s = tx
        .query_one("SELECT kesinlesme_durumu, kesinlesme_tarihi, kesinlesme_elle_tarihi FROM dosya_taraf WHERE id = $1 FOR UPDATE", &[&bag])
        .map_err(hata)?;
    let (eski, eski_t, eski_elle): (String, Option<NaiveDate>, Option<NaiveDate>) = (s.get(0), s.get(1), s.get(2));
    if eski_elle != gun {
        // Konkordato / vefat / vasi işaretini kaldır: kullanıcı artık gün giriyor.
        let elle = [KesinlesmeDurumu::Konkordato.kod(), KesinlesmeDurumu::Vefat.kod(), KesinlesmeDurumu::Vasi.kod(), KesinlesmeDurumu::TehiriIcra.kod()];
        let (yeni, yeni_t) = match gun {
            Some(g) => (durum::elle_kesinlesme(g, bugun).to_string(), Some(g)),
            None => (if elle.contains(&eski.as_str()) { String::new() } else { eski.clone() }, eski_t),
        };
        tx.execute(
            "UPDATE dosya_taraf SET kesinlesme_elle_tarihi = $2,
                    kesinlesme_durumu = CASE WHEN $2::date IS NULL THEN $3 ELSE kesinlesme_durumu END
              WHERE id = $1",
            &[&bag, &gun, &yeni],
        )
        .map_err(hata)?;
        if gun.is_some() {
            // Olay elle kaynakla yazılır; durumu da burada yazarız ki hesap aynı değişikliği ikinci kez kaydetmesin.
            tx.execute("UPDATE dosya_taraf SET kesinlesme_durumu = $2, kesinlesme_tarihi = $3 WHERE id = $1", &[&bag, &yeni, &yeni_t])
                .map_err(hata)?;
            if (&eski, eski_t) != (&yeni, yeni_t) {
                durum_olayi_yaz(
                    &mut tx,
                    &YeniOlay {
                        dosya,
                        dosya_taraf: Some(bag),
                        tur: OlayTur::Kesinlesme,
                        eski: &durum::kesinlesme_metni(&eski, eski_t),
                        yeni: &durum::kesinlesme_metni(&yeni, yeni_t),
                        olay_tarihi: yeni_t,
                        kaynak: OlayKaynak::Elle,
                        aciklama: "Kesinleşme günü elle girildi",
                    },
                )?;
            }
        }
    }
    durum::durumlari_guncelle(&mut tx, Some(dosya), bugun, &|_| {})?;
    let s = tx.query_one("SELECT kesinlesme_durumu, kesinlesme_tarihi FROM dosya_taraf WHERE id = $1", &[&bag]).map_err(hata)?;
    let metin = durum::kesinlesme_metni(&s.get::<_, String>(0), s.get(1));
    tx.commit().map_err(hata)?;
    Ok(metin)
}

// ── HTTP ────────────────────────────────────────────────────────────────────────────────────────

type Yanit = (u16, HashMap<String, String>, Vec<u8>);

fn yanit(durum: u16, govde: Value) -> Yanit {
    let mut h = HashMap::new();
    h.insert("Content-Type".to_string(), "application/json; charset=utf-8".to_string());
    h.insert("Cache-Control".to_string(), "no-store".to_string());
    (durum, h, serde_json::to_vec(&govde).unwrap_or_else(|_| b"{}".to_vec()))
}

fn tam(v: &Value, anahtar: &str) -> Result<i64, String> {
    teb::tam(v, anahtar).ok_or_else(|| format!("'{anahtar}' eksik."))
}

fn sorgu_tam(q: &HashMap<String, String>, anahtar: &str) -> Result<i64, String> {
    q.get(anahtar).and_then(|v| v.trim().parse().ok()).ok_or_else(|| format!("'{anahtar}' eksik."))
}

/// Evrak ekinin sırası (`ek`; yoksa 0 = asıl evrak).
fn ek_sirasi(q: &HashMap<String, String>) -> Result<i16, String> {
    match q.get("ek").map(|v| v.trim()).filter(|v| !v.is_empty()) {
        None => Ok(0),
        Some(v) => v.parse::<i16>().ok().filter(|n| (0..=500).contains(n)).ok_or_else(|| "Ek sırası geçersiz.".to_string()),
    }
}

/// Liste süzgeçleri (sorgu dizesinden).
pub(crate) fn filtre_oku(q: &HashMap<String, String>) -> Filtre {
    Filtre {
        q: q.get("q").cloned().unwrap_or_default(),
        asama: q.get("asama").cloned().unwrap_or_default(),
        liste: crate::icra_listeler::liste_oku(q),
        // `acik=1` eski istemciler için (yalnız açık); yeni istemci `durum` gönderir.
        durum: q.get("durum").cloned().unwrap_or_else(|| if q.get("acik").is_some_and(|v| v == "1") { "acik".into() } else { String::new() }),
        birim: q.get("birim").cloned().unwrap_or_default(),
        dosya_no: q.get("dosya_no").cloned().unwrap_or_default(),
        alacakli: q.get("alacakli").cloned().unwrap_or_default(),
        borclu: q.get("borclu").cloned().unwrap_or_default(),
        yil: q.get("yil").cloned().unwrap_or_default(),
        dosya_tur: q.get("dosya_tur").cloned().unwrap_or_default(),
        acilis_bas: q.get("acilis_bas").and_then(|v| veri::tarih::gun_coz(v)),
        acilis_son: q.get("acilis_son").and_then(|v| veri::tarih::gun_coz(v)),
        tur: q.get("tur").cloned().unwrap_or_default(),
        teblig: q.get("teblig").cloned().unwrap_or_default(),
        mazbata: q.get("mazbata").cloned().unwrap_or_default(),
        kesinlesme: q.get("kesinlesme").cloned().unwrap_or_default(),
        sayfa: q.get("sayfa").and_then(|v| v.parse().ok()).unwrap_or(1),
        boyut: q.get("boyut").and_then(|v| v.parse().ok()).unwrap_or(50),
    }
}

/// Gövdedeki `dosyalar` (seçili dosya kimlikleri); yoksa None.
pub fn dosya_listesi(g: &Value) -> Result<Option<Vec<i64>>, String> {
    match g.get("dosyalar") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) if a.len() <= SECIM_EN_COK => a
            .iter()
            .map(|x| x.as_i64().filter(|d| *d > 0))
            .collect::<Option<Vec<i64>>>()
            .map(Some)
            .ok_or_else(|| "Dosya listesi geçersiz.".to_string()),
        Some(_) => Err(format!("Dosya listesi geçersiz (en çok {SECIM_EN_COK} dosya).")),
    }
}

/// Seçili dosyalara işlemde en çok dosya.
pub const SECIM_EN_COK: usize = 50_000;

/// Gövdedeki `secim` (kimlik dizisi); yoksa / boşsa `None` (süzgeçtekiler).
fn secim_oku(g: &Value) -> Result<Option<std::collections::HashSet<i64>>, String> {
    match g.get("secim") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(a)) if a.is_empty() => Ok(None),
        Some(Value::Array(a)) if a.len() <= SECIM_EN_COK => a
            .iter()
            .map(|x| x.as_i64().filter(|d| *d > 0))
            .collect::<Option<std::collections::HashSet<i64>>>()
            .map(Some)
            .ok_or_else(|| "Seçim geçersiz.".to_string()),
        Some(_) => Err(format!("Seçim geçersiz (en çok {SECIM_EN_COK} kayıt).")),
    }
}
/// Seçim bundan küçükse "Yeniden hesapla" yalnız seçili dosyaları tek tek hesaplar; büyükse hepsini tek geçişte
/// (yerel iş; seçili dosyalar için sonuç aynı).
const HESAP_TEK_TEK_EN_COK: usize = 500;

/// İsteği veritabanı bağlantısıyla işler. `Ok(None)` = böyle bir uç yok.
fn dagit(c: &mut postgres::Client, yontem: &str, uc: &str, q: &HashMap<String, String>, g: &Value) -> Result<Option<Value>, String> {
    let bugun = chrono::Local::now().date_naive();
    let metin = |a: &str| teb::metin(g, a);
    let evet = |a: &str| g.get(a).and_then(Value::as_bool).unwrap_or(false);
    Ok(Some(match (yontem, uc) {
        ("GET", "ozet") => ozet(c)?,
        ("GET", "listeler") => crate::icra_listeler::listeler(c)?,
        ("POST", "liste") => json!({"id": crate::icra_listeler::liste_kaydet(c, teb::tam(g, "id"), &metin("ad"), &metin("aciklama"))?}),
        ("POST", "liste_sil") => {
            crate::icra_listeler::liste_sil(c, tam(g, "id")?)?;
            Value::Null
        }
        ("POST", "liste_ekle") => crate::icra_listeler::liste_ekle(c, tam(g, "id")?, &dosya_listesi(g)?.ok_or("Dosya seçilmedi.")?)?,
        ("POST", "liste_cikar") => crate::icra_listeler::liste_cikar(c, tam(g, "id")?, &dosya_listesi(g)?.ok_or("Dosya seçilmedi.")?)?,
        ("GET", "borclular") => borclu_listesi(c, &filtre_oku(q))?,
        ("GET", "dosya_kimlikleri") => json!(suzulen_dosyalar(c, &filtre_oku(q))?),
        ("GET", "dosya") => dosya_ayrintisi(c, sorgu_tam(q, "id")?)?.ok_or("Dosya bulunamadı.")?,
        // Ana sayfadan veritabanında dosya arama (1.12.2026, `dosya_arama`): numara ve / veya taraf adı, bütün dosyalarda.
        ("GET", "dosya_ara") => crate::dosya_arama::ara(c, q.get("q").map(String::as_str).unwrap_or(""))?,
        ("GET", "gecmis") => gecmis(c, sorgu_tam(q, "dosya")?)?,
        // Güncelleme değişiklikleri (1.12.2026, `icra_degisiklik`): son güncellemeler ve bir güncellemenin ayrıntısı.
        ("GET", "guncellemeler") => {
            let turler: Vec<String> =
                q.get("tur").map(|t| t.split(',').map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()).unwrap_or_default();
            let adet = q.get("adet").and_then(|x| x.parse().ok()).unwrap_or(10);
            crate::icra_degisiklik::guncellemeler(c, &turler, adet)?
        }
        ("GET", "guncelleme") => crate::icra_degisiklik::ayrinti(c, sorgu_tam(q, "id")?)?.ok_or("Güncelleme kaydı bulunamadı.")?,
        ("GET", "ptt") => ptt_hareketleri(c, sorgu_tam(q, "tebligat")?)?,
        ("GET", "kurallar") => kurallar(c)?,
        ("GET", "tebligatlar") => teb_liste::tebligat_listesi(c, &teb_liste::Filtre::oku(q))?,
        ("GET", "tebligat_dosya_kimlikleri") => json!(teb_liste::tebligat_dosyalari(c, &teb_liste::Filtre::oku(q))?),
        // "Tebligatları UYAP'tan al" başlamadan önceki tahmin (gövde: {dosyalar: [kimlik]}); yalnız okur.
        ("POST", "tebligat_istek") => crate::icra_guncelle::tebligat_tahmini(c, &dosya_listesi(g)?.unwrap_or_default())?,
        // "Haciz durumunu UYAP'tan al" başlamadan önceki tahmin (gövde: {dosyalar: [kimlik], banka_cevabi?, konu?, kesinlesme?: bool}); yalnız okur.
        ("POST", "haciz_istek") => {
            let secili = |ad: &str| g.get(ad).and_then(Value::as_bool).unwrap_or(false);
            // Kesinleşme denetimi varsayılan AÇIK (kullanıcı kararı 29.11.2026); gövdede `kesinlesme: false` ile kapatılır.
            let kesinlesme = g.get("kesinlesme").and_then(Value::as_bool).unwrap_or(true);
            let secenek = crate::icra_haciz_indir::Secenek { banka_cevabi: secili("banka_cevabi"), konu: secili("konu"), kesinlesme };
            crate::icra_haciz_indir::tahmin(c, &dosya_listesi(g)?.unwrap_or_default(), secenek, bugun)?
        }
        ("GET", "tur_eslestirme") => teb_liste::tur_eslestirme(c)?,
        ("GET", "dosyalar") => dosya_liste::dosya_listesi(c, &dosya_liste::Filtre::oku(q))?,
        ("GET", "dosyalar_kimlikleri") => {
            json!(dosya_liste::dosya_kimlikleri(c, &dosya_liste::Filtre::oku(q), q.get("mod").map(String::as_str).unwrap_or(""))?)
        }
        ("GET", "dosyalar_istek") => {
            dosya_liste::istek_tahmini(c, &dosya_liste::Filtre::oku(q), q.get("mod").map(String::as_str).unwrap_or(""))?
        }
        // Satırlarda işaretli dosyalarla (gövde: {secim: [dosya]}; süzgeç sorgu satırında) — 1.12.2026.
        ("POST", "dosyalar_kimlikleri") => {
            let mut f = dosya_liste::Filtre::oku(q);
            f.secim = secim_oku(g)?;
            json!(dosya_liste::dosya_kimlikleri(c, &f, q.get("mod").map(String::as_str).unwrap_or(""))?)
        }
        ("POST", "dosyalar_istek") => {
            let mut f = dosya_liste::Filtre::oku(q);
            f.secim = secim_oku(g)?;
            dosya_liste::istek_tahmini(c, &f, q.get("mod").map(String::as_str).unwrap_or(""))?
        }
        // Seçili borçluların dosyaları (Kesinleştirme / Sorgu satırları borçludur; listeler dosya listesidir).
        ("POST", "borclu_dosyalari") => {
            let b: Vec<i64> = secim_oku(g)?.map(|s| s.into_iter().collect()).unwrap_or_default();
            let mut l: Vec<i64> = c
                .query("SELECT DISTINCT dosya_id FROM dosya_taraf WHERE id = ANY($1)", &[&b])
                .map_err(|e| format!("veritabanı: {e}"))?
                .iter()
                .map(|s| s.get(0))
                .collect();
            l.sort_unstable();
            json!(l)
        }
        // Sorgu sekmesi süzgecindeki dosyalar (listeye ekleme / çıkarma).
        ("GET", "sorgu_dosya_kimlikleri") => {
            let (satirlar, _) = crate::icra_sorgu_liste::suzulmus_satirlar(c, &crate::icra_sorgu_liste::Filtre::oku(q), bugun)?;
            let mut gorulen = std::collections::HashSet::new();
            json!(satirlar.iter().map(|s| s.dosya).filter(|d| gorulen.insert(*d)).collect::<Vec<i64>>())
        }
        ("GET", "kesinlestirme") => kesin::kesinlestirme_listesi(c, &kesin::Filtre::oku(q), bugun)?,
        ("GET", "sorgu_listesi") => crate::icra_sorgu_liste::sorgu_listesi(c, &crate::icra_sorgu_liste::Filtre::oku(q), bugun)?,
        ("GET", "sorgu_tur_listesi") => crate::icra_sorgu_tur::tur_listesi(c, q, bugun)?,
        // Büroya alınmayacak dosyalar (05.12.2026): icra dairesi adı ve MTS kuralı (`icra_haric`).
        ("GET", "dosya_haric") => crate::icra_haric::ayar(c)?,
        ("POST", "dosya_haric") => crate::icra_haric::ayar_yaz(c, g)?,
        ("GET", "sorgu_ayarlari") => crate::icra_sorgu_liste::ayarlar(c)?,
        ("POST", "sorgu_ayarlari") => crate::icra_sorgu_liste::ayarlar_yaz(c, g)?,
        // Toplu sorgu sırası (`icra_sorgu_sira`): tahmin, sıraya alma, özet, boşaltma. Çalıştırma `Mod::Sorgu` taramasıdır.
        ("GET", "sorgu_plani") => crate::icra_sorgu_sira::plan_json(c, q, bugun)?,
        ("POST", "sorgu_plani") => crate::icra_sorgu_sira::plan_govdeden(c, g, bugun)?,
        ("POST", "sorgu_sirala") => crate::icra_sorgu_sira::siraya_al(c, g, bugun)?,
        ("GET", "sorgu_sirasi") => crate::icra_sorgu_sira::sira_ozeti(c, bugun)?,
        ("POST", "sorgu_sira_bosalt") => json!({"cikarilan": crate::icra_sorgu_sira::sirayi_bosalt(c)?}),
        // Haciz zinciri (`icra_haciz_kayit`): kayıtlı evrak listesi ve tebligatlardan hesaplanır; UYAP'a gitmez.
        ("GET", "haciz_zincirleri") => crate::icra_haciz_kayit::dosya_zincirleri(c, sorgu_tam(q, "dosya")?, bugun)?,
        ("GET", "haciz_ozeti") => crate::icra_haciz_kayit::ozet(c, bugun)?,
        // Haciz sekmesi (`icra_haciz_liste`): zincirlerin listesi (Tümü / Bekleyen süreler) ve süzgeçteki dosyalar.
        ("GET", "haciz_listesi") => crate::icra_haciz_liste::haciz_listesi(c, q, bugun)?,
        ("GET", "haciz_dosya_kimlikleri") => json!(crate::icra_haciz_liste::dosya_kimlikleri(c, q, bugun)?),
        // Taleplerim: sonuçlananların listede kalacağı gün (büro ayarı). Elle "Tamamlandı" işareti aşağıda (hesap gerekir).
        ("GET", "talep_ayar") => crate::icra_taleplerim::ayar(c)?,
        // Taleplerim ekranı açıkken birkaç saniyede bir: değişiklik varsa liste yenilenir (portal talebi düşünce).
        ("GET", "talep_imza") => crate::icra_taleplerim::imza(c)?,
        ("POST", "talep_ayar") => crate::icra_taleplerim::ayar_yaz(c, g)?,
        ("GET", "haciz_dosya") => crate::icra_haciz_liste::dosya_ayrintisi(c, sorgu_tam(q, "dosya")?, bugun)?,
        ("GET", "maas_haczi") => crate::maas_haczi::dosya_maas(c, sorgu_tam(q, "dosya")?, bugun)?,
        // Dosya penceresi: kayıtlı dosya hesabı ve tahsilat / reddiyat (`icra_mali`); UYAP'a gitmez.
        ("GET", "dosya_mali") => crate::icra_mali::oku(c, sorgu_tam(q, "dosya")?)?,
        ("POST", "haciz_zincir_hesapla") => {
            let s = crate::icra_haciz_kayit::zincirleri_guncelle(c, teb::tam(g, "dosya"), bugun)?;
            json!({"dosya": s.dosya, "zincir": s.zincir, "degisen": s.degisen, "silinen": s.silinen})
        }
        ("GET", "kesinlestirme_kimlikleri") => {
            let (dosyalar, borclular) = kesin::kimlikler(c, &kesin::Filtre::oku(q), q.get("is").map(String::as_str).unwrap_or(""), bugun)?;
            json!({"dosyalar": dosyalar, "borclular": borclular})
        }
        ("GET", "kesinlestirme_istek") => {
            kesin::istek_tahmini(c, &kesin::Filtre::oku(q), q.get("is").map(String::as_str).unwrap_or(""), bugun)?
        }
        // Satırlarda işaretli borçlularla (gövde: {secim: [dosya_taraf]}) — 1.12.2026.
        ("POST", "kesinlestirme_kimlikleri") => {
            let mut f = kesin::Filtre::oku(q);
            f.secim = secim_oku(g)?;
            let (dosyalar, borclular) = kesin::kimlikler(c, &f, q.get("is").map(String::as_str).unwrap_or(""), bugun)?;
            json!({"dosyalar": dosyalar, "borclular": borclular})
        }
        ("POST", "kesinlestirme_istek") => {
            let mut f = kesin::Filtre::oku(q);
            f.secim = secim_oku(g)?;
            kesin::istek_tahmini(c, &f, q.get("is").map(String::as_str).unwrap_or(""), bugun)?
        }
        // Seçili borçlular elle "UYAP'ta kesinleşmiş" (13.12.2026): {borclular: [dosya_taraf]}.
        ("POST", "kesinlesti_isaretle") => {
            let borclular: Vec<i64> = g["borclular"]
                .as_array()
                .filter(|a| !a.is_empty() && a.len() <= SECIM_EN_COK)
                .and_then(|a| a.iter().map(|x| x.as_i64().filter(|n| *n > 0)).collect::<Option<_>>())
                .ok_or("Borçlu seçilmedi.")?;
            json!({"isaretlenen": kesin::elle_kesinlesti(c, &borclular, bugun)?})
        }
        ("POST", "tur_eslestir") => {
            let liste: Vec<(String, String)> = g
                .get("eslesmeler")
                .and_then(Value::as_array)
                .ok_or("Eşleştirme listesi eksik.")?
                .iter()
                .map(|x| (teb::metin(x, "anahtar"), teb::metin(x, "tur")))
                .collect();
            let (eslesme, degisen) = teb_liste::tur_eslestir(c, &liste)?;
            // Tür kesinleşmeyi değiştirir (ör. "Ödeme Emri"): bütün borçlular yeniden hesaplanır.
            let s = durum::durumlari_guncelle(c, None, bugun, &|_| {})?;
            json!({"eslesme": eslesme, "degisen": degisen, "guncellenen": s.guncellenen})
        }
        ("GET", "tatiller") => tatiller(c)?,
        // Dosya bağları (`icra_bag`, 28.11.2026): liste ve kullanıcı onayı / reddi.
        ("GET", "baglar") => crate::icra_bag::bag_listesi(
            c,
            q.get("durum").map(String::as_str).unwrap_or("bekliyor"),
            q.get("dosya").and_then(|v| v.trim().parse().ok()),
        )?,
        ("POST", "bag_karari") => {
            crate::icra_bag::bag_karari(c, tam(g, "id")?, evet("onay"), &metin("kim"))?;
            Value::Null
        }
        // Borçlu sorguları (`borclu_sorgu`, 28.11.2026). Sorgunun kendisi tek dosya işiyle başlar
        // (POST /__icra_guncelle__/dosya {dosya, taraf: false, tebligat: false, sorgu: {borclular, turler}}).
        ("GET", "borclu_sorgulari") => crate::borclu_sorgu::dosya_sorgulari(c, sorgu_tam(q, "dosya")?)?,
        // İşe bağlı belge (`evrak_belge`, 02.12.2026): yalnız kayıtlı veri; belge kayıtlı değilse arayüz tek dosya işini
        // `"belge": {…}` ile başlatır.
        ("GET", "is_belgesi") => {
            let n = |a: &str| q.get(a).and_then(|x| x.parse::<i64>().ok()).filter(|x| *x > 0);
            let ist = json!({"evrak_no": n("evrak"), "talep_no": n("talep"), "kalem": q.get("kalem"), "tensip": q.get("tensip").is_some_and(|x| x == "1"), "ek": n("ek")});
            let ist = crate::evrak_belge::istek_coz(&ist)?.ok_or("Belge isteği yok.")?;
            crate::evrak_belge::cozumle(c, sorgu_tam(q, "dosya")?, &ist)?
        }
        ("GET", "evrak_listesi") => crate::evrak_belge::dosya_evraklari(c, sorgu_tam(q, "dosya")?)?,
        ("GET", "evrak_belge") => crate::evrak_belge::oku_ek(c, sorgu_tam(q, "dosya")?, i32::try_from(sorgu_tam(q, "no")?).map_err(|_| "Evrak numarası geçersiz.")?, ek_sirasi(q)?)?,
        ("GET", "evrak_belge_pdf") => crate::evrak_belge::pdf(c, sorgu_tam(q, "dosya")?, i32::try_from(sorgu_tam(q, "no")?).map_err(|_| "Evrak numarası geçersiz.")?)?,
        ("POST", "borclu_islem_durumu") => {
            let d = IslemDurumu::coz(&metin("durum")).ok_or("Geçersiz işlem durumu.")?;
            crate::borclu_sorgu::borclu_islem_durumu_ata(c, tam(g, "bag")?, d, &metin("notu"), gun_coz(&g["bekleme_bitis"])?)?;
            Value::Null
        }
        ("GET", "haciz_ayarlari") => crate::borclu_sorgu::haciz_ayarlari(c)?,
        ("POST", "haciz_ayarlari") => crate::borclu_sorgu::haciz_ayarlari_yaz(c, g)?,
        ("GET", "banka_rehberi") => crate::borclu_sorgu::rehber_listesi(c)?,
        // Tapuda kamu haczi olabilecek kurumlar ve kullanıcının kurum başına kararı (`sorgu_varlik`).
        ("GET", "kamu_adaylari") => crate::sorgu_varlik::kamu_adaylari(c)?,
        ("POST", "kamu_karari") => json!({"guncellenen_hisse": crate::sorgu_varlik::kamu_karari(c, &metin("anahtar"), evet("kamu"))?}),
        ("POST", "banka_rehberi_karar") => {
            let eft = i32::try_from(tam(g, "eft")?).map_err(|_| "EFT kodu geçersiz.")?;
            crate::borclu_sorgu::rehber_karari(c, eft, g.get("uyap_banka_id").and_then(Value::as_i64), evet("listede_yok"))?;
            Value::Null
        }
        ("POST", "satis_karari") => {
            crate::icra_bag::satis_karari(c, tam(g, "dosya")?, evet("onay"))?;
            Value::Null
        }
        ("POST", "kural") => {
            let id = kural_kaydet(c, &KuralGirdisi::oku(g))?;
            let s = durum::durumlari_guncelle(c, None, bugun, &|_| {})?;
            json!({"id": id, "guncellenen": s.guncellenen})
        }
        ("POST", "kural_varsayilan") => {
            kural_varsayilana(c, tam(g, "id")?)?;
            let s = durum::durumlari_guncelle(c, None, bugun, &|_| {})?;
            json!({"guncellenen": s.guncellenen})
        }
        ("POST", "kural_sil") => {
            kural_sil(c, tam(g, "id")?)?;
            let s = durum::durumlari_guncelle(c, None, bugun, &|_| {})?;
            json!({"guncellenen": s.guncellenen})
        }
        ("POST", "tatil") => {
            tatil_kaydet(c, gun_coz(&g["tarih"])?.ok_or("Tarih eksik.")?, &metin("aciklama"))?;
            let s = durum::durumlari_guncelle(c, None, bugun, &|_| {})?;
            json!({"guncellenen": s.guncellenen})
        }
        ("POST", "tatil_toplu") => {
            // Birden çok tatil tek seferde (ör. bir yılın sabit tarihli resmî tatilleri); yeniden hesap bir kez yapılır.
            let liste = g.get("tatiller").and_then(Value::as_array).ok_or("Tatil listesi eksik.")?;
            if liste.is_empty() || liste.len() > 100 {
                return Err("Tatil listesi boş ya da çok uzun.".into());
            }
            for t in liste {
                tatil_kaydet(c, gun_coz(&t["tarih"])?.ok_or("Tarih eksik.")?, &teb::metin(t, "aciklama"))?;
            }
            let s = durum::durumlari_guncelle(c, None, bugun, &|_| {})?;
            json!({"eklenen": liste.len(), "guncellenen": s.guncellenen})
        }
        ("POST", "tatil_sil") => {
            tatil_sil(c, gun_coz(&g["tarih"])?.ok_or("Tarih eksik.")?)?;
            let s = durum::durumlari_guncelle(c, None, bugun, &|_| {})?;
            json!({"guncellenen": s.guncellenen})
        }
        ("POST", "haciz_sirasi") => {
            haciz_sirasi_ata(c, tam(g, "tebligat")?, g.get("sira").and_then(Value::as_i64))?;
            Value::Null
        }
        ("POST", "mazbata_isle") => {
            let dosya = kunyeden_dosya(c, &metin("birim_id"), &metin("dosya_no"), g.get("dosya_tur_kod").and_then(Value::as_i64).unwrap_or(-1) as i32)?;
            let satirlar: Vec<String> = g.get("metin").and_then(Value::as_array).ok_or("Belge yazısı eksik.")?
                .iter().take(2000).filter_map(|x| x.as_str().map(|x| x.chars().take(500).collect())).collect();
            e_mazbata_isle(c, dosya, &metin("belge"), &satirlar, teb::tam(g, "tebligat"), bugun)?
        }
        ("POST", "mazbata_bag_secenek") => {
            let dosya = kunyeden_dosya(c, &metin("birim_id"), &metin("dosya_no"), g.get("dosya_tur_kod").and_then(Value::as_i64).unwrap_or(-1) as i32)?;
            mazbata_bag_secenekleri(c, dosya, g.get("evrak").ok_or("Mazbata evrakı eksik.")?)?
        }
        ("POST", "mazbata_bagla") => {
            let no = |a: &str| g.get(a).and_then(Value::as_i64).and_then(|n| i32::try_from(n).ok()).filter(|n| *n > 0);
            mazbata_bagla_sonuclu(c, tam(g, "dosya")?, no("tebligat").ok_or("Tebligat seçilmedi.")?, no("mazbata"),
                                  gun_coz(g.get("teblig_tarihi").unwrap_or(&Value::Null))?, evet("iade"), bugun)?
        }
        // Büro antetleri (Ayarlar → Antetlerim, Armonia Yazı "Antet" menüsü; bkz. antet.rs)
        ("GET", "antetler") => crate::antet::liste(c)?,
        ("GET", "antet_varsayilan") => crate::antet::varsayilan(c)?,
        ("POST", "antet_ekle") => crate::antet::ekle(
            c, &metin("ad"), &metin("resim"),
            g.get("genislik").and_then(Value::as_f64).unwrap_or(0.0),
            g.get("yukseklik").and_then(Value::as_f64).unwrap_or(0.0),
            evet("varsayilan"),
        )?,
        ("POST", "antet_sil") => {
            crate::antet::sil(c, tam(g, "id")?)?;
            Value::Null
        }
        ("POST", "antet_varsayilan") => {
            crate::antet::varsayilan_yap(c, teb::tam(g, "id"))?;
            Value::Null
        }
        ("POST", "antet_ad") => {
            crate::antet::ad_ata(c, tam(g, "id")?, &metin("ad"))?;
            Value::Null
        }
        // IBAN kayıtları (Ayarlar penceresi ve "Parayı iste"; bkz. iban.rs)
        ("GET", "ibanlar") => crate::iban::liste(c)?,
        ("POST", "iban_ekle") => crate::iban::ekle(c, &metin("iban"), &metin("etiket"), evet("varsayilan"))?,
        ("POST", "iban_sil") => {
            crate::iban::sil(c, tam(g, "id")?)?;
            Value::Null
        }
        ("POST", "iban_varsayilan") => {
            crate::iban::varsayilan_yap(c, tam(g, "id")?)?;
            Value::Null
        }
        ("POST", "iban_etiket") => {
            crate::iban::etiket_ata(c, tam(g, "id")?, &metin("etiket"))?;
            Value::Null
        }
        ("GET", "alacakli_ibanlar") => crate::iban::alacakli_liste(c)?,
        ("GET", "alacakli_iban") => crate::iban::alacakli_oku(
            c,
            q.get("birim_id").map(String::as_str).unwrap_or(""),
            q.get("dosya_no").map(String::as_str).unwrap_or(""),
        )?,
        ("POST", "alacakli_iban") => crate::iban::alacakli_kaydet(c, &metin("birim_id"), &metin("dosya_no"), &metin("birim_adi"), &metin("iban"))?,
        ("POST", "alacakli_iban_sil") => {
            crate::iban::alacakli_sil(c, &metin("birim_id"), &metin("dosya_no"))?;
            Value::Null
        }
        ("POST", "itiraz") => {
            itiraz_ata(c, tam(g, "bag")?, evet("edildi"), gun_coz(&g["tarih"])?, bugun)?;
            Value::Null
        }
        ("POST", "kesinlesme_elle") => {
            kesinlesme_elle(c, tam(g, "bag")?, &metin("durum"), bugun)?;
            Value::Null
        }
        ("POST", "kesinlesme_tarihi") => json!({ "kesinlesme": kesinlesme_tarihi_elle(c, tam(g, "bag")?, gun_coz(&g["tarih"])?, bugun)? }),
        // Toplu (05.12.2026): seçili ya da süzgeçteki dosyalar pasife / aktife alınır. Değişmeyen dosyaya dokunulmaz.
        ("POST", "islem_durumu_toplu") => {
            let d = IslemDurumu::coz(&metin("durum")).ok_or("Geçersiz işlem durumu.")?;
            if d == IslemDurumu::Beklemede {
                return Err("Toplu işlemde yalnız Aktif ya da Pasif seçilebilir.".into());
            }
            let idler = dosya_listesi(g)?.ok_or("Dosya seçilmedi.")?;
            let mut degisen = 0;
            for id in &idler {
                let eski: Option<String> = c.query_opt("SELECT islem_durumu FROM dosya WHERE id = $1", &[id]).map_err(hata)?.map(|r| r.get(0));
                if eski.as_deref().is_some_and(|e| e != d.kod()) {
                    veri::islem_durumu_ata(c, *id, d, &metin("notu"), None)?;
                    degisen += 1;
                }
            }
            json!({"degisen": degisen, "dosya_sayisi": idler.len()})
        }
        ("POST", "islem_durumu") => {
            let d = IslemDurumu::coz(&metin("durum")).ok_or("Geçersiz işlem durumu.")?;
            veri::islem_durumu_ata(c, tam(g, "dosya")?, d, &metin("notu"), gun_coz(&g["bekleme_bitis"])?)?;
            Value::Null
        }
        ("POST", "hesapla") => match dosya_listesi(g)? {
            Some(idler) if idler.len() <= HESAP_TEK_TEK_EN_COK => {
                let (mut guncellenen, mut olay) = (0, 0);
                for d in &idler {
                    let s = durum::durumlari_guncelle(c, Some(*d), bugun, &|_| {})?;
                    guncellenen += s.guncellenen;
                    olay += s.olay;
                }
                json!({"guncellenen": guncellenen, "olay": olay, "dosya_sayisi": idler.len()})
            }
            secim => {
                let s = durum::durumlari_guncelle(c, teb::tam(g, "dosya"), bugun, &|_| {})?;
                json!({"guncellenen": s.guncellenen, "olay": s.olay, "dosya_sayisi": secim.map(|x| x.len())})
            }
        },
        _ => return Ok(None),
    }))
}

/// `/__cu__/veri/…` isteği. `capraz_site`: tarayıcı isteğin başka bir siteden geldiğini bildirdi
/// (yazma istekleri o zaman reddedilir).
/// `hesap`: isteğin sahibi (kimlik.rs); yalnız iletişim notunu yazanı belirlemek için kullanılır (uçlar büroya açık).
/// Günlük iş raporunu açan: (hesap, yönetici mi). Hesap istekten (vekil sunucu / tünel), yoksa bu bilgisayarda girişli
/// hesap. Büroda kaydı olmayan hesap üye sayılır; pasif hesap reddedilir.
fn rapor_yetkisi<C: GenericClient>(c: &mut C, hesap: Option<&str>) -> Result<(String, bool), String> {
    let h = hesap.map(str::to_string).or_else(crate::kimlik::ofis_hesabi).map(|h| h.trim().to_string()).filter(|h| !h.is_empty());
    let h = h.ok_or("Oturum hesabı bilinmiyor: raporu görmek için programa giriş yapın.")?;
    let kayit: Option<(bool, bool)> =
        c.query_opt("SELECT aktif, rol = 'yonetici' FROM kullanici WHERE hesap_adi = $1", &[&h]).map_err(hata)?.map(|r| (r.get(0), r.get(1)));
    match kayit {
        Some((false, _)) => Err("Bu hesap büroda pasif; raporu göremez.".into()),
        Some((true, y)) => Ok((h, y)),
        None => Ok((h, false)),
    }
}

/// Rapor ekranının yetki bilgisi: kim, yönetici mi; yöneticiye seçilebilecek personel listesi.
fn rapor_yetki_json<C: GenericClient>(c: &mut C, ben: &str, yonetici: bool) -> Result<Value, String> {
    let personeller: Vec<Value> = if yonetici {
        c.query("SELECT hesap_adi, ad FROM kullanici WHERE aktif ORDER BY ad, hesap_adi", &[])
            .map_err(hata)?
            .iter()
            .map(|r| json!({"hesap": r.get::<_, String>(0), "ad": r.get::<_, String>(1)}))
            .collect()
    } else {
        Vec::new()
    };
    Ok(json!({"ben": ben, "yonetici": yonetici, "personeller": personeller}))
}

pub async fn handle(method: &str, path: &str, query: &str, body: &[u8], capraz_site: bool, hesap: Option<&str>) -> Yanit {
    let yontem = method.trim().to_uppercase();
    let uc = path.trim_start_matches('/').trim_start_matches(ON_EK).trim_matches('/').to_string();
    if yontem != "GET" && capraz_site {
        return yanit(403, json!({"ok": false, "error": "Bu istek başka bir siteden geldi; reddedildi."}));
    }
    if !crate::veritabani::hazir() {
        return yanit(503, json!({"ok": false, "kod": "E-402", "error": "Büro veritabanı hazır değil."}));
    }
    let mut q: HashMap<String, String> = url::form_urlencoded::parse(query.as_bytes()).into_owned().collect();
    // Çalışanın avukat kapsamı sunucuda eklenir (aşağıda); istemciden gelen değer yok sayılır.
    q.remove(AVUKAT_KAPSAMI);
    // Dosya penceresinden PDF (dosya_pdf.rs): gövde = belge modeli; yanıt PDF (veritabanı kullanılmaz).
    if yontem == "POST" && uc == "dosya_pdf" {
        let model: Value = match serde_json::from_slice(body) {
            Ok(v) => v,
            Err(_) => return yanit(400, json!({"ok": false, "error": "İstek gövdesi JSON değil."})),
        };
        let sonuc = tokio::task::spawn_blocking(move || crate::dosya_pdf::uret(&model).map(|b| (b, crate::dosya_pdf::dosya_adi(&model)))).await;
        return match sonuc {
            Ok(Ok((bayt, ad))) => {
                let mut h = HashMap::new();
                h.insert("Content-Type".to_string(), "application/pdf".to_string());
                let kodlu: String = url::form_urlencoded::byte_serialize(ad.as_bytes()).collect::<String>().replace('+', "%20");
                h.insert("Content-Disposition".to_string(), format!("attachment; filename=\"dosya.pdf\"; filename*=UTF-8''{kodlu}"));
                h.insert("Cache-Control".to_string(), "no-store".to_string());
                (200, h, bayt)
            }
            Ok(Err(e)) => yanit(400, json!({"ok": false, "error": format!("PDF hazırlanamadı: {e}")})),
            Err(e) => yanit(500, json!({"ok": false, "error": format!("İşlem tamamlanamadı: {e}")})),
        };
    }
    // Kayıtlı evrak belgesinin PDF'i, ikili (05.12.2026; eski `evrak_belge_pdf` base64 JSON'du). Belge değişmedikçe
    // tarayıcı önbelleğinden açılır: adresteki `v` belgenin alım zamanıdır, belge yenilenince adres de değişir.
    // Çevrilemeyen belgede 422 + {neden}: arayüz okunan metni gösterir.
    if yontem == "GET" && uc == "evrak_pdf" {
        let (dosya, no, ek) = match (sorgu_tam(&q, "dosya"), sorgu_tam(&q, "no").ok().and_then(|n| i32::try_from(n).ok()), ek_sirasi(&q)) {
            (Ok(d), Some(n), Ok(e)) => (d, n, e),
            _ => return yanit(400, json!({"ok": false, "error": "Dosya, evrak numarası ya da ek sırası geçersiz."})),
        };
        let sonuc = tokio::task::spawn_blocking(move || {
            let mut c = crate::veritabani::baglanti()?;
            let c: &mut postgres::Client = &mut c;
            crate::evrak_belge::pdf_bayt(c, dosya, no, ek)
        })
        .await;
        return match sonuc {
            Ok(Ok(Ok(bayt))) => {
                let mut h = HashMap::new();
                h.insert("Content-Type".to_string(), "application/pdf".to_string());
                h.insert("Content-Disposition".to_string(), if ek > 0 { format!("inline; filename=\"evrak-{no}-ek{ek}.pdf\"") } else { format!("inline; filename=\"evrak-{no}.pdf\"") });
                h.insert("Cache-Control".to_string(), "private, max-age=604800".to_string());
                h.insert("X-Content-Type-Options".to_string(), "nosniff".to_string());
                (200, h, bayt)
            }
            Ok(Ok(Err(neden))) => yanit(422, json!({"ok": false, "pdf": null, "neden": neden})),
            Ok(Err(e)) => yanit(404, json!({"ok": false, "error": e})),
            Err(e) => yanit(500, json!({"ok": false, "error": format!("İşlem tamamlanamadı: {e}")})),
        };
    }
    // Taleplerim Excel'i (personel raporu dahil): ikili yanıt; süzgeç haciz_listesi ile aynı sorgu.
    if yontem == "GET" && uc == "taleplerim_excel" {
        let hesap = hesap.map(str::to_string);
        let sonuc = tokio::task::spawn_blocking(move || {
            let mut c = crate::veritabani::baglanti()?;
            let c: &mut postgres::Client = &mut c;
            // Çok avukatlı oturum: Excel'de de yalnız çalışanın görebileceği avukatların dosyaları.
            let _kapsam = crate::avukat_veri::istek_kapsami_kur(Some(crate::avukat_veri::kullanici_kapsami(c, hesap.as_deref())?));
            crate::icra_haciz_liste::talep_excel(c, &q, chrono::Local::now().date_naive())
        })
        .await;
        return match sonuc {
            Ok(Ok(bayt)) => {
                let mut h = HashMap::new();
                h.insert("Content-Type".to_string(), "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string());
                let ad = format!("Taleplerim_{}.xlsx", chrono::Local::now().format("%Y%m%d_%H%M"));
                h.insert("Content-Disposition".to_string(), format!("attachment; filename=\"{ad}\""));
                h.insert("Cache-Control".to_string(), "no-store".to_string());
                (200, h, bayt)
            }
            Ok(Err(e)) => yanit(500, json!({"ok": false, "error": e})),
            Err(e) => yanit(500, json!({"ok": false, "error": format!("İşlem tamamlanamadı: {e}")})),
        };
    }
    // Günlük iş raporunun PDF'i (gunluk_rapor.rs): ekrandaki raporla aynı kapsam ve yetki; `gun` verilirse arşivden.
    // PDF'teki dosya bağlantıları `gunluk_rapor::BAGLANTI_KOKU`'na gider; `bolumler`: yazılacak bölümler (virgüllü).
    // POST (12.12.2026, PDF öncesi düzenleme ekranı): gövde `{rapor, bolumler, duzen: {cikan, degisen}}`; rapor ekranda
    // düzenlenmiş (satır çıkarılmış / metin değiştirilmiş) rapordur. Üye yalnız kendi raporunu yazdırır (başkası süzülür);
    // düzenleme PDF'in sonunda not olarak yazar (kullanıcı kararı). Veritabanı ve arşiv değişmez.
    if (yontem == "GET" || yontem == "POST") && uc == "gunluk_rapor_pdf" {
        let hesap = hesap.map(str::to_string);
        let govde: Value = if yontem == "POST" {
            match serde_json::from_slice(body) {
                Ok(v) => v,
                Err(_) => return yanit(400, json!({"ok": false, "error": "İstek gövdesi JSON değil."})),
            }
        } else {
            Value::Null
        };
        let sonuc = tokio::task::spawn_blocking(move || -> Result<(Vec<u8>, String), String> {
            let mut c = crate::veritabani::baglanti()?;
            let c: &mut postgres::Client = &mut c;
            let (ben, yonetici) = rapor_yetkisi(c, hesap.as_deref())?;
            let bugun = chrono::Local::now().date_naive();
            // Çok avukatlı oturum: PDF'te de yalnız çalışanın görebileceği avukatların dosyaları.
            let _kapsam_koruyucu = crate::avukat_veri::istek_kapsami_kur(Some(crate::avukat_veri::kullanici_kapsami(c, hesap.as_deref())?));
            let kapsam = crate::avukat_veri::istek_kapsami();
            if govde.is_object() {
                let mut v = govde["rapor"].clone();
                if !v["kisiler"].is_array() {
                    return Err("Rapor gövdesi eksik.".into());
                }
                if !yonetici {
                    v = crate::gunluk_rapor::suz(v, Some(&ben));
                }
                crate::gunluk_rapor::avukat_kapsami_uygula(c, &mut v, kapsam.as_ref())?;
                v["duzenleme"] = json!({"cikan": govde["duzen"]["cikan"].as_u64().unwrap_or(0), "degisen": govde["duzen"]["degisen"].as_u64().unwrap_or(0)});
                // Çıkarılan satırlar özet sayılarından da düşer.
                crate::gunluk_rapor::ozet_yeniden(&mut v);
                if govde["sade"] == json!(true) {
                    let ad = format!("Gunluk_Rapor_Sade_{}.pdf", v["bas"].as_str().unwrap_or(""));
                    return Ok((crate::gunluk_rapor::sade_pdf(&v, crate::gunluk_rapor::BAGLANTI_KOKU)?, ad));
                }
                let ad = format!("Gunluk_Is_Raporu_{}.pdf", v["bas"].as_str().unwrap_or(""));
                let bolumler = crate::gunluk_rapor::bolum_secimi(govde["bolumler"].as_str());
                return Ok((crate::gunluk_rapor::pdf(&v, crate::gunluk_rapor::BAGLANTI_KOKU, &bolumler)?, ad));
            }
            let v = match q.get("gun").filter(|g| !g.trim().is_empty()) {
                Some(g) => {
                    let gun = crate::icra_veri::tarih::gun_coz(g).ok_or("Gün anlaşılamadı.")?;
                    let goren = if yonetici { q.get("personel").map(|p| p.trim().to_string()).filter(|p| !p.is_empty()) } else { Some(ben.clone()) };
                    let v = crate::gunluk_rapor::arsiv_oku(c, gun, None)?.ok_or("Bu günün arşivi yok.")?;
                    let mut v = crate::gunluk_rapor::suz(v, goren.as_deref());
                    crate::gunluk_rapor::avukat_kapsami_uygula(c, &mut v, kapsam.as_ref())?;
                    v
                }
                None => {
                    let mut k = crate::gunluk_rapor::Kapsam::oku(&q, bugun)?;
                    if !yonetici {
                        k.personel = Some(ben.clone());
                    }
                    k.bakan = Some(ben);
                    crate::gunluk_rapor::rapor(c, &k, bugun)?
                }
            };
            // Sade rapor (15.12.2026): `sade=1`.
            if q.get("sade").map(String::as_str) == Some("1") {
                let ad = format!("Gunluk_Rapor_Sade_{}.pdf", v["bas"].as_str().unwrap_or(""));
                return Ok((crate::gunluk_rapor::sade_pdf(&v, crate::gunluk_rapor::BAGLANTI_KOKU)?, ad));
            }
            let ad = format!("Gunluk_Is_Raporu_{}.pdf", v["bas"].as_str().unwrap_or(""));
            // Bağlantılar her zaman cokluuyap.com'a (12.12.2026; eskiden istemcinin adresiydi, ofiste 127.0.0.1 açılıyordu).
            let bolumler = crate::gunluk_rapor::bolum_secimi(q.get("bolumler").map(String::as_str));
            Ok((crate::gunluk_rapor::pdf(&v, crate::gunluk_rapor::BAGLANTI_KOKU, &bolumler)?, ad))
        })
        .await;
        return match sonuc {
            Ok(Ok((bayt, ad))) => {
                let mut h = HashMap::new();
                h.insert("Content-Type".to_string(), "application/pdf".to_string());
                h.insert("Content-Disposition".to_string(), format!("attachment; filename=\"{ad}\""));
                h.insert("Cache-Control".to_string(), "no-store".to_string());
                (200, h, bayt)
            }
            Ok(Err(e)) => yanit(400, json!({"ok": false, "error": e})),
            Err(e) => yanit(500, json!({"ok": false, "error": format!("İşlem tamamlanamadı: {e}")})),
        };
    }
    // Excel: ikili yanıt (JSON zarfı yok); dosya istemcinin tarayıcısında indirilir.
    if yontem == "GET" && uc == "tebligatlar_excel" {
        let hesap = hesap.map(str::to_string);
        let sonuc = tokio::task::spawn_blocking(move || {
            let mut c = crate::veritabani::baglanti()?;
            let c: &mut postgres::Client = &mut c;
            let _kapsam = crate::avukat_veri::istek_kapsami_kur(Some(crate::avukat_veri::kullanici_kapsami(c, hesap.as_deref())?));
            teb_liste::tebligat_excel(c, &teb_liste::Filtre::oku(&q))
        })
        .await;
        return match sonuc {
            Ok(Ok(bayt)) => {
                let mut h = HashMap::new();
                h.insert("Content-Type".to_string(), "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet".to_string());
                let ad = format!("Tebligatlar_{}.xlsx", chrono::Local::now().format("%Y%m%d_%H%M"));
                h.insert("Content-Disposition".to_string(), format!("attachment; filename=\"{ad}\""));
                h.insert("Cache-Control".to_string(), "no-store".to_string());
                (200, h, bayt)
            }
            Ok(Err(e)) => yanit(500, json!({"ok": false, "error": e})),
            Err(e) => yanit(500, json!({"ok": false, "error": format!("İşlem tamamlanamadı: {e}")})),
        };
    }
    let g: Value = if body.is_empty() {
        json!({})
    } else {
        match serde_json::from_slice(body) {
            Ok(v) => v,
            Err(_) => return yanit(400, json!({"ok": false, "error": "İstek gövdesi JSON değil."})),
        }
    };
    let hesap = hesap.map(str::to_string);
    let sonuc = tokio::task::spawn_blocking(move || {
        let mut q = q;
        let mut c = crate::veritabani::baglanti()?;
        // Çok avukatlı oturum (aşama 6–7, 14.12.2026): avukat uçları; listeler çalışanın avukat kapsamıyla süzülür.
        if let Some(v) = avukat_ucu(&mut *c, &yontem, &uc, &q, &g, hesap.as_deref())? {
            return Ok(Some(v));
        }
        let kapsam = crate::avukat_veri::kullanici_kapsami(&mut *c, hesap.as_deref())?;
        if !kapsam.hepsi {
            q.insert(AVUKAT_KAPSAMI.to_string(), kapsam.idler.iter().map(i64::to_string).collect::<Vec<_>>().join(","));
        }
        // Bütün listeler (icra_listeler::suz, Günlük Rapor) bu isteğin kapsamıyla süzülür; istek bitince silinir.
        let _kapsam_koruyucu = crate::avukat_veri::istek_kapsami_kur(Some(kapsam));
        // İletişim notları (`icra_iletisim`): notu yazan oturumdan alınır; ekleme ve okuma var, silme / düzeltme yok.
        match (yontem.as_str(), uc.as_str()) {
            ("GET", "iletisim_notlari") => return crate::icra_iletisim::oku(&mut *c, sorgu_tam(&q, "dosya")?, hesap.as_deref()).map(Some),
            ("POST", "iletisim_notu") => return crate::icra_iletisim::ekle(&mut *c, &g, hesap.as_deref()).map(Some),
            // Taraf telefonları (`taraf_telefon`): ekleyen / işaretleyen oturumdaki kişi.
            ("POST", "taraf_telefon_duzenle") => {
                let id = g.get("id").and_then(Value::as_i64).ok_or("Numara kimliği geçersiz.")?;
                return crate::taraf_telefon::duzenle(&mut *c, id, &teb::metin(&g, "numara"), &teb::metin(&g, "aciklama")).map(Some);
            }
            ("POST", "taraf_telefon") | ("POST", "taraf_telefon_durum") => {
                let kim = crate::icra_iletisim::ben(&mut *c, hesap.as_deref())?.map(|k| k.1).unwrap_or_default();
                return if uc == "taraf_telefon" {
                    let bag = g.get("bag").and_then(Value::as_i64).ok_or("Dosya tarafı geçersiz.")?;
                    crate::taraf_telefon::ekle(&mut *c, bag, &teb::metin(&g, "numara"), &teb::metin(&g, "aciklama"), "elle", &kim)
                } else {
                    let id = g.get("id").and_then(Value::as_i64).ok_or("Numara kimliği geçersiz.")?;
                    crate::taraf_telefon::durum(&mut *c, id, g.get("ulasilamiyor").and_then(Value::as_bool).unwrap_or(false), &kim)
                }
                .map(Some);
            }
            // Günlük iş raporu (gunluk_rapor.rs): yönetici herkesi ya da seçtiği kişiyi, üye yalnız kendini görür.
            ("GET", "gunluk_rapor") => {
                let (ben, yonetici) = rapor_yetkisi(&mut *c, hesap.as_deref())?;
                let bugun = chrono::Local::now().date_naive();
                let mut k = crate::gunluk_rapor::Kapsam::oku(&q, bugun)?;
                if !yonetici {
                    k.personel = Some(ben.clone());
                }
                k.bakan = Some(ben.clone());
                let mut v = crate::gunluk_rapor::rapor(&mut *c, &k, bugun)?;
                v["yetki"] = rapor_yetki_json(&mut *c, &ben, yonetici)?;
                return Ok(Some(v));
            }
            ("GET", "gunluk_rapor_arsiv") => {
                let (ben, yonetici) = rapor_yetkisi(&mut *c, hesap.as_deref())?;
                let goren = (!yonetici).then_some(ben.as_str());
                let mut v = match q.get("gun").filter(|g| !g.trim().is_empty()) {
                    Some(g) => {
                        let gun = crate::icra_veri::tarih::gun_coz(g).ok_or("Gün anlaşılamadı.")?;
                        let mut v = crate::gunluk_rapor::arsiv_oku(&mut *c, gun, goren)?.ok_or("Bu günün arşivi yok.")?;
                        // Yönetici arşivde de tek kişiyi seçebilir.
                        if let Some(p) = q.get("personel").filter(|p| yonetici && !p.trim().is_empty()) {
                            v = crate::gunluk_rapor::suz(v, Some(p.trim()));
                        }
                        crate::gunluk_rapor::avukat_kapsami_uygula(&mut *c, &mut v, crate::avukat_veri::istek_kapsami().as_ref())?;
                        v
                    }
                    None => crate::gunluk_rapor::arsiv_listesi(&mut *c, goren)?,
                };
                v["yetki"] = rapor_yetki_json(&mut *c, &ben, yonetici)?;
                return Ok(Some(v));
            }
            ("POST", "gunluk_rapor_ayar") => {
                let (_, yonetici) = rapor_yetkisi(&mut *c, hesap.as_deref())?;
                if !yonetici {
                    return Err("Arşiv saatini yalnız yönetici değiştirebilir.".into());
                }
                return crate::gunluk_rapor::arsiv_saati_yaz(&mut *c, &teb::metin(&g, "arsiv_saati")).map(Some);
            }
            // Elle yazılan iş kaydı: kişi oturumdan; yalnız kendi kaydını ekler ve siler.
            ("POST", "gunluk_is_kaydi") => {
                let (ben, _) = rapor_yetkisi(&mut *c, hesap.as_deref())?;
                return crate::gunluk_rapor::elle_ekle(&mut *c, &ben, &g, chrono::Local::now().date_naive()).map(Some);
            }
            ("POST", "gunluk_is_kaydi_sil") => {
                let (ben, _) = rapor_yetkisi(&mut *c, hesap.as_deref())?;
                let id = g.get("id").and_then(Value::as_i64).ok_or("Kayıt kimliği geçersiz.")?;
                return crate::gunluk_rapor::elle_sil(&mut *c, &ben, id).map(Some);
            }
            // Taleplerim: elle "Tamamlandı" işareti ve geri alma; işaretleyen oturumun hesabı (personel raporu).
            ("POST", "talep_tamam") => {
                let yazan = hesap.clone().or_else(crate::kimlik::ofis_hesabi).unwrap_or_default();
                let dosya = g.get("dosya").and_then(Value::as_i64).filter(|d| *d > 0).ok_or("Dosya kimliği geçersiz.")?;
                return crate::icra_taleplerim::tamam_yaz(&mut *c, &teb::metin(&g, "anahtar"), dosya, g.get("geri").and_then(Value::as_bool).unwrap_or(false), &yazan).map(Some);
            }
            _ => {}
        }
        dagit(&mut c, &yontem, &uc, &q, &g)
    })
    .await;
    match sonuc {
        Ok(Ok(Some(veri))) => yanit(200, json!({"ok": true, "veri": veri})),
        Ok(Ok(None)) => yanit(404, json!({"ok": false, "error": "Böyle bir uç yok."})),
        Ok(Err(e)) => {
            let sunucu_hatasi = e.starts_with("veritabanı") || e.contains("büro veritabanı");
            yanit(if sunucu_hatasi { 500 } else { 400 }, json!({"ok": false, "error": e}))
        }
        Err(e) => yanit(500, json!({"ok": false, "error": format!("İşlem tamamlanamadı: {e}")})),
    }
}

// ── Çok avukatlı oturum uçları (aşama 4–7, 14.12.2026) ──────────────────────────────────────────

/// Sorgu parametrelerine sunucunun eklediği avukat kapsamı (virgüllü `avukat.id`; yoksa bütün avukatlar). Listeler
/// (`icra_dosyalar::Filtre`, …) satırları buna göre süzer. İstemciden gelen aynı adlı değer `handle`'da silinir.
pub const AVUKAT_KAPSAMI: &str = "__avukat_kapsami";

/// Sorgudaki avukat kapsamı: None = bütün avukatlar.
pub fn avukat_kapsami_oku(q: &HashMap<String, String>) -> Option<crate::avukat_veri::AvukatKapsami> {
    let v = q.get(AVUKAT_KAPSAMI)?;
    let idler: Vec<i64> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    Some(crate::avukat_veri::AvukatKapsami { hepsi: false, idler, uyap: Vec::new() })
}

/// UYAP dosya kartından (birimId + dosyaNo; Armonia Yazı'nın bağlı dosyası) büro dosyası.
fn karttan_dosya<C: GenericClient>(c: &mut C, birim_id: &str, dosya_no: &str) -> Result<Option<i64>, String> {
    Ok(c
        .query_opt(
            "SELECT d.id FROM dosya d JOIN birim b ON b.id = d.birim_id WHERE b.birim_id = $1 AND d.dosya_no = $2 ORDER BY d.id LIMIT 1",
            &[&birim_id.trim(), &dosya_no.trim()],
        )
        .map_err(hata)?
        .map(|s| s.get(0)))
}

/// Dosyanın avukat bilgisi (dosya penceresi "İmzalayan avukat" seçicisi, Armonia Yazı, 121 talebi): bağlı avukatlar
/// (çip), seçili imzalayan, çözüm (`avukat`: imzalayan belli; `sor`: kullanıcıya sorulmalı) ve çalışanın seçebilecekleri.
fn dosya_avukat_json<C: GenericClient>(c: &mut C, dosya: i64, kapsam: &crate::avukat_veri::AvukatKapsami) -> Result<Value, String> {
    use crate::avukat_veri as av;
    let cipler = av::cipler(c)?;
    let bagli = av::dosya_avukatlari(c, dosya)?;
    let secili: Option<i64> =
        c.query_opt("SELECT imzalayan_avukat_id FROM dosya WHERE id = $1", &[&dosya]).map_err(hata)?.and_then(|s| s.get(0));
    let cozum = av::imzalayani_coz(c, dosya)?;
    let bilgiler = av::avukat_bilgileri(c)?;
    let cip_anahtarli = |id: i64| -> Option<Value> {
        let mut v = cipler.get(&id)?.clone();
        v["uyap"] = json!(bilgiler.iter().find(|a| a.id == id).map(|a| a.anahtar.clone()));
        v["izinli"] = json!(kapsam.izinli(id));
        Some(v)
    };
    let bagli_cip: Vec<Value> = bagli.iter().filter_map(|i| cip_anahtarli(*i)).collect();
    Ok(json!({"dosya": dosya, "bagli": bagli_cip, "imzalayan": secili, "cozum": cozum, "coklu": av::coklu_mu(),
              "imzalayan_anahtar": match &cozum { av::Imzalayan::Avukat(a) => cip_anahtarli(*a).and_then(|v| v.get("uyap").cloned()), _ => None }}))
}

/// Avukat uçları; uç bu değilse None.
///   GET  avukatlar                   — çip menüsü: kapsamdaki avukatlar + oturum durumları
///   GET  dosya_avukat ?dosya= | ?birim_id=&dosya_no=   — dosyanın avukat bilgisi
///   POST imzalayan {dosya, avukat|null}                 — ortak dosyada imzalayan seçimi (kapsamdaki, dosyaya bağlı avukat)
///   POST avukat_dagilimi {dosyalar, gonderim}           — toplu iş plan kutusu: "12 dosya Av. A, 5 dosya Av. B ile"
///   GET  avukat_yetkileri / POST avukat_yetkileri {kullanici, avukatlar} / POST avukat_renk {avukat, renk} — yönetici
fn avukat_ucu<C: GenericClient>(c: &mut C, yontem: &str, uc: &str, q: &HashMap<String, String>, g: &Value, hesap: Option<&str>) -> Result<Option<Value>, String> {
    use crate::avukat_veri as av;
    let yonetici_mi = |c: &mut C| -> Result<(), String> {
        let (_, y) = rapor_yetkisi(c, hesap)?;
        if y { Ok(()) } else { Err("Bu ayarı yalnız yönetici değiştirebilir.".into()) }
    };
    Ok(Some(match (yontem, uc) {
        ("GET", "avukatlar") => {
            let kapsam = av::kullanici_kapsami(c, hesap)?;
            let yonetici = rapor_yetkisi(c, hesap).map(|x| x.1).unwrap_or(false);
            json!({"avukatlar": av::avukat_ozetleri(c, &kapsam)?, "coklu": av::coklu_mu(), "yonetici": yonetici,
                   "varsayilan": crate::uyap_proxy::varsayilan_avukat_anahtari(), "cerez": av::AVUKAT_CEREZI})
        }
        ("GET", "dosya_avukat") => {
            let kapsam = av::kullanici_kapsami(c, hesap)?;
            let dosya = match q.get("dosya").and_then(|d| d.trim().parse::<i64>().ok()) {
                Some(d) => Some(d),
                None => karttan_dosya(c, q.get("birim_id").map(String::as_str).unwrap_or(""), q.get("dosya_no").map(String::as_str).unwrap_or(""))?,
            };
            match dosya {
                Some(d) => dosya_avukat_json(c, d, &kapsam)?,
                None => json!({"dosya": Value::Null, "bagli": [], "imzalayan": Value::Null, "coklu": av::coklu_mu()}),
            }
        }
        ("POST", "imzalayan") => {
            let dosya = g.get("dosya").and_then(Value::as_i64).filter(|d| *d > 0).ok_or("Dosya kimliği geçersiz.")?;
            let avukat = g.get("avukat").and_then(Value::as_i64);
            let kapsam = av::kullanici_kapsami(c, hesap)?;
            if let Some(a) = avukat {
                if !kapsam.izinli(a) {
                    return Err("Bu avukatla iş yapma yetkiniz yok.".into());
                }
                let bagli = av::dosya_avukatlari(c, dosya)?;
                if !bagli.is_empty() && !bagli.contains(&a) {
                    return Err("Bu avukat dosyada vekil görünmüyor (dosya listesini UYAP'tan alın).".into());
                }
            }
            av::imzalayan_ayarla(c, dosya, avukat)?;
            dosya_avukat_json(c, dosya, &kapsam)?
        }
        ("POST", "avukat_dagilimi") => {
            let dosyalar: Vec<i64> = g.get("dosyalar").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
            let gonderim = g.get("gonderim").and_then(Value::as_bool).unwrap_or(false);
            let kapsam = av::kullanici_kapsami(c, hesap)?;
            av::dagilim(c, &dosyalar, &kapsam, gonderim)?
        }
        ("GET", "avukat_yetkileri") => {
            yonetici_mi(c)?;
            av::yetki_matrisi(c)?
        }
        ("POST", "avukat_yetkileri") => {
            yonetici_mi(c)?;
            let kullanici = g.get("kullanici").and_then(Value::as_i64).ok_or("Çalışan kimliği geçersiz.")?;
            let avukatlar: Vec<i64> = g.get("avukatlar").and_then(Value::as_array).map(|a| a.iter().filter_map(Value::as_i64).collect()).unwrap_or_default();
            av::kullanici_avukatlarini_ayarla(c, kullanici, &avukatlar)?;
            av::kapsam_onbellegini_temizle();
            av::yetki_matrisi(c)?
        }
        ("POST", "avukat_renk") => {
            yonetici_mi(c)?;
            let avukat = g.get("avukat").and_then(Value::as_i64).ok_or("Avukat kimliği geçersiz.")?;
            av::renk_ayarla(c, avukat, g.get("renk").and_then(Value::as_str).unwrap_or(""))?;
            av::yetki_matrisi(c)?
        }
        _ => return Ok(None),
    }))
}

// ── Testler ─────────────────────────────────────────────────────────────────────────────────────

/// Gerçek veritabanı üzerinde senaryo; `veritabani::tests::uctan_uca` içinden çağrılır.
#[cfg(test)]
pub(crate) fn veritabani_senaryosu(c: &mut postgres::Client) {
    use crate::icra_kayit as kayit;
    use crate::icra_veri::{dosya_kunyesi_kaydet, ham_tarihleri_turet, YargiTuru};
    let g = |y, a, d| NaiveDate::from_ymd_opt(y, a, d).unwrap();
    let sessiz = |_: &str| {};
    let bos = HashMap::new();
    let al = |c: &mut postgres::Client, uc: &str, q: &[(&str, &str)]| -> Value {
        let q: HashMap<String, String> = q.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
        dagit(c, "GET", uc, &q, &json!({})).unwrap().unwrap()
    };
    let gonder = |c: &mut postgres::Client, uc: &str, govde: Value| dagit(c, "POST", uc, &HashMap::new(), &govde);

    let kunye = |no: &str| json!({"dosyaId": "x", "dosyaNo": no, "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35,
                                   "dosyaTur": "İcra Dosyası", "birimAdi": "İzmir 1. İcra Dairesi", "birimId": 1001});
    let (d1, _) = dosya_kunyesi_kaydet(c, &kunye("2026/5"), Some(YargiTuru::Icra.kod())).unwrap();
    let (d2, _) = dosya_kunyesi_kaydet(c, &kunye("2026/6"), None).unwrap();
    kayit::dosya_taraf_kaydet(
        c,
        d1,
        &[json!({"adi": "X BANKASI A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum", "vekil": "[AYŞE KAYA]"}),
          json!({"adi": "AHMET YILMAZ", "rol": "Borçlu", "kisiKurum": "Kişi"}),
          json!({"adi": "IŞIL ÇİÇEK", "rol": "Borçlu", "kisiKurum": "Kişi"})],
        &sessiz,
    )
    .unwrap();
    kayit::dosya_taraf_kaydet(c, d2, &[json!({"adi": "MEHMET DEMİR", "rol": "Borçlu", "kisiKurum": "Kişi"})], &sessiz).unwrap();
    kayit::dosya_ayrinti_kaydet(c, d1, &json!({"takibinTuru": "0", "takibinYolu": "1", "takibinSekli": "7", "alacakKalemToplamTutar": 3762.9,
        "takibinTuruAciklama": "İlamlı Takip", "takibinYoluAciklama": "İlamların İcrası",
        "takibinSekliAciklama": " ÖRNEK: 4-5 Para Borcuna Dair İcra Emri - Eski No: 53 "})).unwrap();
    crate::icra_mali::veritabani_senaryosu(c, d1);
    crate::icra_iletisim::veritabani_senaryosu(c, d1);
    let m = al(c, "dosya_mali", &[("dosya", &d1.to_string())]);
    assert!(m["tahsilat"].as_array().unwrap().is_empty() && m["alim"]["tahsilat"].is_string(), "{m}");
    let teb_id: i64 = c
        .query_one(
            "INSERT INTO tebligat_barkod (dosya_id, birim_evrak_no, tebligat_turu, evrak_tarihi, evrak_aciklama, barkod, ptt_durumu,
                                          son_islem_tarihi, teslim_sekli)
             VALUES ($1, 10, 'Ödeme Emri', '01/10/2026', 'Normal Tebligat[BORÇLU AHMET YILMAZ]', '4007663523293', 'TESLİM EDİLDİ',
                     '05/10/2026 14:30', 'Muhataba bizzat teslim') RETURNING id",
            &[&d1],
        )
        .unwrap()
        .get(0);
    ham_tarihleri_turet(c, "tebligat_barkod", teb_id).unwrap();
    veri::ptt_hareketlerini_yaz(c, teb_id, &json!({"hareketDongu": [{"tarih": "05/10/2026", "saat": "14:30", "aciklama": "TESLİM EDİLDİ", "il": "İZMİR"}]})).unwrap();

    // Süreler: doğrulama, çakışma, dağılım
    assert!(gonder(c, "kural", json!({"gun": 0})).is_err());
    assert!(gonder(c, "kural", json!({"gun": 400})).is_err());
    let v = gonder(c, "kural", json!({"ad": "Varsayılan", "gun": 7})).unwrap().unwrap();
    let varsayilan = v["id"].as_i64().unwrap();
    assert_eq!(v["guncellenen"], 3, "kural girilince bütün borçlular hesaplanır");
    assert!(gonder(c, "kural", json!({"ad": "çift", "gun": 5})).unwrap_err().contains("zaten"));
    let ozel = gonder(c, "kural", json!({"takibin_turu": "0", "takibin_yolu": " 1 ", "ad": "İlamsız", "gun": "10"})).unwrap().unwrap()["id"].as_i64().unwrap();
    assert!(gonder(c, "kural", json!({"id": varsayilan, "takibin_turu": "0", "takibin_yolu": "1", "gun": 7})).is_err(), "düzenlerken de çakışma denetlenir");
    gonder(c, "kural", json!({"id": varsayilan, "ad": "Varsayılan (7 gün)", "gun": 7})).unwrap();
    let k = al(c, "kurallar", &[]);
    assert_eq!(k["kurallar"].as_array().unwrap().len(), 2);
    assert_eq!(k["kurallar"][0]["ad"], "Varsayılan (7 gün)");
    assert_eq!(
        k["dagilim"][0],
        json!({"turu": "0", "yolu": "1", "sekli": "7", "adet": 1, "ornek": "İzmir 1. İcra Dairesi 2026/5", "turu_ad": "İlamlı Takip",
               "yolu_ad": "İlamların İcrası", "sekli_ad": "ÖRNEK: 4-5 Para Borcuna Dair İcra Emri - Eski No: 53", "ornek_no": "4-5"})
    );
    // Kural adları: tür + yol seçilmiş, şekil "hepsi"
    assert_eq!((&k["kurallar"][1]["turu_ad"], &k["kurallar"][1]["yolu_ad"], &k["kurallar"][1]["sekli_ad"]), (&json!("İlamlı Takip"), &json!("İlamların İcrası"), &json!("")));
    // Ağaç: dosyalarda görülen tür → yol → şekil, dosya sayısıyla (UYAP listesi henüz alınmadı)
    assert_eq!(k["agac"][0]["kod"], "0");
    assert_eq!((&k["agac"][0]["ad"], &k["agac"][0]["adet"]), (&json!("İlamlı Takip"), &json!(1)));
    assert_eq!(k["agac"][0]["yollar"][0]["sekiller"][0], json!({"kod": "7", "ad": "ÖRNEK: 4-5 Para Borcuna Dair İcra Emri - Eski No: 53", "ornek_no": "4-5", "adet": 1}));
    assert_eq!(k["liste_zamani"], Value::Null);
    // Kodlar sırayla seçilir: türsüz yol ya da yolsuz şekil olmaz
    assert!(gonder(c, "kural", json!({"takibin_yolu": "1", "gun": 7})).unwrap_err().contains("önce takip türü"));
    assert!(gonder(c, "kural", json!({"takibin_turu": "0", "takibin_sekli": "7", "gun": 7})).unwrap_err().contains("önce takip yolu"));
    assert_eq!(k["takip_turu_bilinmeyen"], 1);
    // Dosya sayısı: kurala düşen dosyalar (takip türü okunmamış olan varsayılana düşer)
    assert_eq!((&k["kurallar"][0]["adet"], &k["kurallar"][1]["adet"]), (&json!(1), &json!(1)));
    assert_eq!((&k["kurallar"][0]["varsayilan"]["gun"], &k["kurallar"][1]["varsayilan"]), (&json!(7), &Value::Null));
    assert_eq!((&k["kurallar"][0]["elle_degisti"], &k["kurallar"][1]["elle_degisti"]), (&json!(true), &json!(true)), "ad hazırdan farklı");
    // Hazır kural: itiraz süresi kesinleşmeden uzun olamaz; silinemez; varsayılana döner ve elle işareti kalkar
    assert!(gonder(c, "kural", json!({"id": varsayilan, "gun": 5, "itiraz_gun": 7})).unwrap_err().contains("kısa olamaz"));
    assert!(gonder(c, "kural_sil", json!({"id": varsayilan})).unwrap_err().contains("silinemez"));
    gonder(c, "kural_varsayilan", json!({"id": varsayilan})).unwrap();
    let k0 = &al(c, "kurallar", &[])["kurallar"][0];
    assert_eq!((&k0["ad"], &k0["gun"], &k0["itiraz_gun"], &k0["elle_degisti"]), (&json!("Varsayılan (tüm takipler)"), &json!(7), &json!(7), &json!(false)));
    // Hazır değerlerle aynı kaydedilirse elle sayılmaz; bir alan değişince sayılır
    let hazir = json!({"id": varsayilan, "ad": "Varsayılan (tüm takipler)", "gun": 7, "itiraz_gun": 7, "itiraz_durdurur": true, "dayanak": ""});
    gonder(c, "kural", hazir.clone()).unwrap();
    assert_eq!(al(c, "kurallar", &[])["kurallar"][0]["elle_degisti"], false);
    let mut degisik = hazir.clone();
    degisik["itiraz_durdurur"] = json!(false);
    gonder(c, "kural", degisik).unwrap();
    assert_eq!(al(c, "kurallar", &[])["kurallar"][0]["itiraz_durdurur"], false);
    assert_eq!(al(c, "kurallar", &[])["kurallar"][0]["elle_degisti"], true);
    gonder(c, "kural", hazir).unwrap();
    assert!(gonder(c, "kural_varsayilan", json!({"id": ozel})).unwrap_err().contains("hazır bir varsayılanı yok"));

    // Dosya penceresi: en özel kural uygulanır
    let d = al(c, "dosya", &[("id", &d1.to_string())]);
    assert_eq!(d["kunye"]["dosya_no"], "2026/5");
    assert_eq!((&d["takip"]["kesinlesme_suresi_gun"], &d["takip"]["kural"], &d["takip"]["alacak_toplam"]), (&json!(10), &json!("İlamsız"), &json!("3762.90")));
    assert_eq!((&d["takip"]["turu_ad"], &d["takip"]["yolu_ad"], &d["takip"]["ornek_no"]), (&json!("İlamlı Takip"), &json!("İlamların İcrası"), &json!("4-5")));
    assert!(d["takip"]["okunma"].is_string());
    let taraflar = d["taraflar"].as_array().unwrap();
    assert_eq!(taraflar.len(), 3);
    assert_eq!((&taraflar[0]["rol_etiket"], &taraflar[0]["vekiller"], &taraflar[0]["tuzel"]), (&json!("Alacaklı"), &json!("AYŞE KAYA"), &json!(true)));
    assert_eq!(taraflar[1]["ad"], "AHMET YILMAZ");
    assert_eq!(d["tebligatlar"][0]["muhatap"], "BORÇLU AHMET YILMAZ");
    assert_eq!((&d["tebligatlar"][0]["borclu"], &d["tebligatlar"][0]["hareket_sayisi"]), (&json!("AHMET YILMAZ"), &json!(1)));
    assert_eq!(al(c, "ptt", &[("tebligat", &teb_id.to_string())])[0]["yer"], "İZMİR");
    // Ana sayfa veritabanı araması (dosya_arama): numara, taraf adı (Türkçe harf duyarsız), mahkeme adı, vekiller.
    let ara = |c: &mut postgres::Client, q: &str| al(c, "dosya_ara", &[("q", q)])["sonuclar"].as_array().unwrap().clone();
    let s = ara(c, "2026/5");
    assert_eq!((s.len(), &s[0]["id"], &s[0]["icra"], &s[0]["mahkeme"]), (1, &json!(d1), &json!(true), &json!("İzmir 1. İcra Dairesi")));
    assert_eq!((&s[0]["taraflar"][0]["rol"], &s[0]["taraflar"][0]["vekiller"][0]), (&json!("Alacaklı"), &json!("AYŞE KAYA")));
    assert_eq!(s[0]["uyap"]["dosyaNo"], "2026/5");
    assert!(ara(c, "yılmaz").iter().any(|x| x["id"] == json!(d1)), "adla, Türkçe harf duyarsız");
    assert_eq!(ara(c, "İZMİR 1. icra dairesi 2026/5").len(), 1, "yapıştırılan mahkeme + numara");
    assert!(ara(c, "2026/5 zzzyok").is_empty());
    assert!(ara(c, "icra dairesi").is_empty(), "numarasız aramada en az bir kelime taraf adında geçmeli");
    assert_eq!(ara(c, "2026/6").len(), 1, "başka numara yalnız kendisini bulur");
    assert!(dagit(c, "GET", "dosya_ara", &[("q".to_string(), "ab".to_string())].into_iter().collect(), &json!({})).is_err());
    assert!(dagit(c, "GET", "dosya", &bos, &json!({})).is_err(), "id eksik");
    assert!(dagit(c, "GET", "olmayan", &bos, &json!({})).unwrap().is_none());

    // Hesap: 10 günlük süreyle 05.10 tebliğ → 15.10 son gün, 16.10 kesinleşme
    durum::durumlari_guncelle(c, None, g(2026, 10, 6), &sessiz).unwrap();
    let ahmet = al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1].clone();
    assert_eq!(ahmet["kesinlesme"], "Kesinleşme Bekliyor (16.10.2026)");
    assert_eq!(ahmet["tebligat"], "Tebliğ Edildi (05.10.2026) — Muhataba bizzat teslim");
    assert_eq!(ahmet["asama_metni"], "Tebliğ (05.10.2026)");
    // Tatil eklenince gün kayar (16.10 Cuma tatil → 19.10 Pazartesi)
    gonder(c, "tatil", json!({"tarih": "16.10.2026", "aciklama": "Deneme tatili"})).unwrap();
    assert_eq!(al(c, "tatiller", &[]), json!([{"tarih": "2026-10-16", "aciklama": "Deneme tatili"}]));
    assert!(gonder(c, "tatil", json!({"tarih": "olmaz"})).is_err());
    let ahmet_bag = ahmet["bag"].as_i64().unwrap();
    assert_eq!(al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1]["kesinlesme"], "Kesinleşme Bekliyor (19.10.2026)");
    gonder(c, "tatil_sil", json!({"tarih": "2026-10-16"})).unwrap();
    assert_eq!(al(c, "tatiller", &[]), json!([]));
    // Toplu tatil (bir yılın sabit tarihli resmî tatilleri): hepsi yazılır, yeniden hesap bir kez; aynı gün yinelenmez.
    let toplu = gonder(c, "tatil_toplu", json!({"tatiller": [{"tarih": "2026-10-16", "aciklama": "Deneme 1"}, {"tarih": "2026-10-29", "aciklama": "Cumhuriyet Bayramı"}]})).unwrap().unwrap();
    assert_eq!(toplu["eklenen"], 2);
    gonder(c, "tatil_toplu", json!({"tatiller": [{"tarih": "2026-10-29", "aciklama": "Cumhuriyet Bayramı"}]})).unwrap();
    assert_eq!(al(c, "tatiller", &[]).as_array().unwrap().len(), 2);
    assert_eq!(al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1]["kesinlesme"], "Kesinleşme Bekliyor (19.10.2026)");
    assert!(gonder(c, "tatil_toplu", json!({"tatiller": []})).is_err() && gonder(c, "tatil_toplu", json!({"tatiller": [{"tarih": "olmaz"}]})).is_err());
    gonder(c, "tatil_sil", json!({"tarih": "2026-10-16"})).unwrap();
    gonder(c, "tatil_sil", json!({"tarih": "2026-10-29"})).unwrap();
    assert_eq!(al(c, "tatiller", &[]), json!([]));
    // Tebligat işinin tahmini: yalnız veritabanı. Dosya başına evrak listesi 1 + dosyayı UYAP'ta bulma 1 (az dosyada
    // tek tek arama); icra dosyası olmayan / bulunmayan kimlik atlanır.
    let t = gonder(c, "tebligat_istek", json!({"dosyalar": [d1, 999_999_999i64]})).unwrap().unwrap();
    assert_eq!((&t["dosya"], &t["atlanan"], &t["bulma"], &t["liste_ile"], &t["istek"], &t["sure_sn"]),
               (&json!(1), &json!(1), &json!(1), &json!(false), &json!(2), &json!(7)), "{t}");   // 2 istek × ortalama 3,5 sn
    assert_eq!(t["ptt_sure_sn"].as_i64().unwrap(), t["ptt"].as_i64().unwrap() * 10);
    assert_eq!(gonder(c, "tebligat_istek", json!({})).unwrap().unwrap()["dosya"], 0, "kapsam boşsa istek de yok");
    // Haciz durumu tahmini: tebligat tahmini + indirilecek belgeler, yalnız KAPSAMDAKİ dosyalar için (kullanıcı kararı
    // 29.11.2026: takibi itirazlı, durdurulmuş ya da kesinleşmemiş dosyaya istek atılmaz). Bu dosyada rolümüz işaretli
    // değil, öteki kimlik veritabanında yok: ikisi de kapsam dışı, istek yok. Kapsamdaki dosyanın tahmini
    // `icra_haciz_indir::veritabani_senaryosu` içinde sınanır.
    let h = gonder(c, "haciz_istek", json!({"dosyalar": [d1, 999_999_999i64], "banka_cevabi": true})).unwrap().unwrap();
    assert_eq!((&h["secilen"], &h["dosya"], &h["istek"], &h["belge"], &h["banka_cevabi_secili"]), (&json!(2), &json!(0), &json!(0), &json!(0), &json!(true)), "{h}");
    assert_eq!(h["kapsam_disi"], json!({"toplam": 2, "kesinlesmemis": 0, "durmus": 0, "diger": 2}), "{h}");

    // Özet ve liste
    let o = al(c, "ozet", &[]);
    assert_eq!((&o["icra_dosya"], &o["borclu"], &o["tebligat"]), (&json!(2), &json!(3), &json!(1)));
    assert_eq!(o["birimler"], json!([{"ad": "İzmir 1. İcra Dairesi", "birim_id": "1001", "acik": 2}]));
    let adet = |o: &Value, kod: &str| o["asamalar"].as_array().unwrap().iter().find(|a| a["kod"] == kod).map(|a| a["adet"].clone());
    assert_eq!((adet(&o, "teblig"), adet(&o, "takip_talebi")), (Some(json!(1)), Some(json!(2))));
    let l = al(c, "borclular", &[]);
    assert_eq!(l["toplam"], 3);
    assert_eq!((&l["satirlar"][0]["borclu"], &l["satirlar"][0]["alacakli"]), (&json!("AHMET YILMAZ"), &json!("X BANKASI A.Ş.")), "aşama günü olan önce");
    assert_eq!(al(c, "borclular", &[("asama", "teblig")])["toplam"], 1);
    assert_eq!(al(c, "borclular", &[("q", "isil cicek")])["satirlar"][0]["borclu"], "IŞIL ÇİÇEK", "Türkçe-duyarsız arama");
    assert_eq!(al(c, "borclular", &[("q", "2026/6")])["satirlar"][0]["borclu"], "MEHMET DEMİR");
    assert_eq!(al(c, "borclular", &[("q", "x bankası ahmet")])["toplam"], 1);
    assert_eq!(al(c, "borclular", &[("q", "yok böyle biri")])["toplam"], 0);
    // Borçlunun tebligatları ve başlık süzgeçleri
    let ahmet_satir = l["satirlar"][0].clone();
    assert_eq!(ahmet_satir["tebligatlar"].as_array().unwrap().len(), 1, "borçlunun bütün tebligatları satırda");
    assert_eq!((&ahmet_satir["tebligatlar"][0]["barkod"], &ahmet_satir["tebligatlar"][0]["uyan"]), (&json!("4007663523293"), &json!(false)));
    assert_eq!(ahmet_satir["tebligatlar"][0]["kesinlesme"], ahmet_satir["kesinlesme"], "ödeme emri satırı borçlunun kesinleşmesini taşır");
    assert_eq!(ahmet_satir["tebligatlar"][0]["kesinlesme_yok"], json!(false));
    assert_eq!(l["satirlar"][1]["tebligatlar"], json!([]));
    assert_eq!(l["secenekler"]["tur"], json!([{"deger": "Ödeme Emri", "etiket": "Ödeme Emri", "adet": 1}]));
    assert_eq!(l["secenekler"]["teblig"][0]["deger"], "TESLİM EDİLDİ");
    assert_eq!(l["secenekler"]["mazbata"], json!([{"deger": "yok", "etiket": "Dönmedi", "adet": 1}]));
    let kes = l["secenekler"]["kesinlesme"].as_array().unwrap();
    assert_eq!(kes[0], json!({"deger": "-", "etiket": "Henüz hesaplanmadı", "adet": 2}));
    assert_eq!(kes[1], json!({"deger": "kesinlesme_bekliyor", "etiket": "Kesinleşme Bekliyor", "adet": 1}));
    let t = al(c, "borclular", &[("tur", "odeme")]);
    assert_eq!((&t["toplam"], &t["satirlar"][0]["tebligatlar"][0]["uyan"]), (&json!(1), &json!(true)), "yazarak: içinde geçen, Türkçe-duyarsız");
    assert_eq!(al(c, "borclular", &[("tur", "=Ödeme Emri"), ("teblig", "=TESLİM EDİLDİ")])["toplam"], 1);
    assert_eq!(al(c, "borclular", &[("tur", "=Ödeme")])["toplam"], 0, "listeden seçilen: tam eşleşme");
    assert_eq!(al(c, "borclular", &[("tur", "odeme"), ("teblig", "iade")])["toplam"], 0, "aynı tebligatta birlikte aranır");
    assert_eq!(al(c, "borclular", &[("mazbata", "yok")])["toplam"], 1);
    let m = al(c, "borclular", &[("mazbata", "var")]);
    assert_eq!(m["toplam"], 0);
    assert_eq!(m["secenekler"]["mazbata"][0]["deger"], "yok", "bir süzgecin seçenekleri kendi seçiminden etkilenmez");
    assert_eq!(m["secenekler"]["tur"], json!([]), "diğer süzgeçlerin seçenekleri daralır");
    assert_eq!(al(c, "borclular", &[("kesinlesme", "kesinlesme_bekliyor")])["satirlar"][0]["borclu"], "AHMET YILMAZ");
    let k = al(c, "borclular", &[("kesinlesme", "-")]);
    assert_eq!((&k["toplam"], &k["secenekler"]["tur"]), (&json!(2), &json!([])));
    assert_eq!(al(c, "borclular", &[("kesinlesme", "-"), ("tur", "odeme")])["toplam"], 0);
    let sayfa = al(c, "borclular", &[("boyut", "2"), ("sayfa", "2")]);
    assert_eq!((sayfa["toplam"].clone(), sayfa["satirlar"].as_array().unwrap().len()), (json!(3), 1));
    c.execute("UPDATE dosya SET durum_kod = 1 WHERE id = $1", &[&d2]).unwrap();
    assert_eq!(al(c, "borclular", &[("acik", "1")])["toplam"], 2);

    // Künye süzgeçleri: daire, alacaklı, borçlu, yıl, dosya türü, açılış tarihi, durum; borçlusuz dosya
    let (d3, _) = dosya_kunyesi_kaydet(
        c,
        &json!({"dosyaId": "y", "dosyaNo": "2025/77", "dosyaDurumKod": 1, "dosyaDurum": "Kapalı", "dosyaTurKod": 36, "dosyaTur": "MTS",
                "birimAdi": "Ankara 3. İcra Dairesi", "birimId": 2002, "dosyaAcilisTarihi": "15.03.2025"}),
        Some(YargiTuru::Icra.kod()),
    )
    .unwrap();
    kayit::dosya_taraf_kaydet(c, d3, &[json!({"adi": "Y FAKTORİNG A.Ş.", "rol": "Alacaklı", "kisiKurum": "Kurum"})], &sessiz).unwrap();
    assert_eq!(al(c, "borclular", &[("durum", "acik")])["toplam"], 2);
    let k = al(c, "borclular", &[("durum", "kapali")]);
    assert_eq!((&k["toplam"], &k["dosya_sayisi"]), (&json!(2), &json!(2)), "kapalı: MEHMET'in dosyası + borçlusuz dosya");
    let h = al(c, "borclular", &[]);
    assert_eq!((&h["toplam"], &h["dosya_sayisi"]), (&json!(4), &json!(3)));
    let bos_satir = h["satirlar"].as_array().unwrap().iter().find(|s| s["dosya"] == d3).unwrap().clone();
    assert_eq!((&bos_satir["bag"], &bos_satir["borclu"], &bos_satir["alacakli"]), (&Value::Null, &json!(""), &json!("Y FAKTORİNG A.Ş.")));
    assert_eq!((&bos_satir["acilis_tarihi"], &bos_satir["dosya_tur"], &bos_satir["tebligatlar"]), (&json!("2025-03-15"), &json!("MTS"), &json!([])));
    assert_eq!(al(c, "borclular", &[("asama", "teblig")])["toplam"], 1, "aşama seçilince borçlusuz dosya gelmez");
    // Daire: yazı = içinde geçen, Türkçe-duyarsız; `=` tam
    assert_eq!(al(c, "borclular", &[("birim", "izmir")])["toplam"], 3);
    assert_eq!(al(c, "borclular", &[("birim", "=Ankara 3. İcra Dairesi")])["toplam"], 1);
    assert_eq!(al(c, "borclular", &[("birim", "=Ankara")])["toplam"], 0);
    // Daire "Tümünü seç" sonra bazılarını kaldır: `!` = listedekiler hariç; `!` tek başına hepsi
    assert_eq!(al(c, "borclular", &[("birim", "!")])["toplam"], 4);
    assert_eq!(al(c, "borclular", &[("birim", "!Ankara 3. İcra Dairesi")])["toplam"], 3);
    assert_eq!(al(c, "borclular", &[("birim", "!Ankara 3. İcra Dairesi\nİzmir 1. İcra Dairesi")])["toplam"], 0);
    let s = al(c, "borclular", &[("birim", "!Ankara 3. İcra Dairesi")]);
    assert_eq!(s["secenekler"]["birim"].as_array().unwrap().len(), 2, "hariç tutulan daire seçeneklerde kalır (geri eklenebilsin)");
    assert_eq!(al(c, "borclular", &[("dosya_tur", "!MTS")])["toplam"], 3, "kodlu süzgeçte de hariç");
    assert_eq!(al(c, "borclular", &[("alacakli", "!Y FAKTORİNG A.Ş.")])["dosya_sayisi"], 2);
    // Dosya no: ayrı sütun ve süzgeç
    assert_eq!(al(c, "borclular", &[("dosya_no", "=2025/77")])["satirlar"][0]["dosya"], d3);
    assert_eq!(al(c, "borclular", &[("dosya_no", "2026/")])["dosya_sayisi"], 2);
    assert_eq!(al(c, "borclular", &[])["secenekler"]["dosya_no"].as_array().unwrap().len(), 3);
    // Alacaklı: dosyanın alacaklılarından biri
    assert_eq!(al(c, "borclular", &[("alacakli", "x bankasi")])["toplam"], 2, "X BANKASI'nın dosyasındaki iki borçlu");
    assert_eq!(al(c, "borclular", &[("alacakli", "=Y FAKTORİNG A.Ş.")])["dosya_sayisi"], 1);
    // Borçlu
    assert_eq!(al(c, "borclular", &[("borclu", "isil")])["satirlar"][0]["borclu"], "IŞIL ÇİÇEK");
    assert_eq!(al(c, "borclular", &[("borclu", "=AHMET YILMAZ")])["toplam"], 1);
    // Yıl ve tür (kodlu: tam değer)
    assert_eq!(al(c, "borclular", &[("yil", "2025")])["toplam"], 1);
    assert_eq!(al(c, "borclular", &[("yil", "2026"), ("dosya_tur", "İcra Dosyası")])["toplam"], 3);
    assert_eq!(al(c, "borclular", &[("dosya_tur", "MTS")])["satirlar"][0]["dosya"], d3);
    // MTS'den gelen dosya: açılıştan önce düzenlenmiş ödeme emri tebligatı → "İcra Dosyası (MTS'den)" ayrı süzgeç değeri
    let (dm, _) = dosya_kunyesi_kaydet(
        c,
        &json!({"dosyaId": "m", "dosyaNo": "2026/900", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
                "birimAdi": "İzmir Abonelik Sözleşmeleri İcra Dairesi", "birimId": 3003, "dosyaAcilisTarihi": "02.10.2026"}),
        Some(YargiTuru::Icra.kod()),
    )
    .unwrap();
    c.execute("INSERT INTO tebligat_barkod (dosya_id, birim_evrak_no, tebligat_turu, evrak_tarihi, evrak_gunu) VALUES ($1, 1, 'Ödeme Emri', '03/09/2026', '2026-09-03')", &[&dm]).unwrap();
    let m = al(c, "borclular", &[("dosya_tur", "İcra Dosyası (MTS'den)")]);
    assert_eq!((&m["toplam"], &m["satirlar"][0]["dosya"], &m["satirlar"][0]["mts_kaynakli"]), (&json!(1), &json!(dm), &json!(true)));
    assert_eq!(al(c, "borclular", &[("dosya_tur", "İcra Dosyası"), ("dosya_no", "=2026/900")])["toplam"], 0, "ayrı değer");
    assert!(al(c, "borclular", &[])["secenekler"]["dosya_tur"].as_array().unwrap().iter().any(|x| x["deger"] == "İcra Dosyası (MTS'den)"));
    assert_eq!(al(c, "dosya", &[("id", &dm.to_string())])["kunye"]["mts_kaynakli"], true);
    assert_eq!(al(c, "dosya", &[("id", &d3.to_string())])["kunye"]["mts_kaynakli"], false, "MTS dosyasının kendisi değil");
    c.execute("DELETE FROM dosya WHERE id = $1", &[&dm]).unwrap();
    // Açılış tarihi aralığı (açılışı bilinmeyen dosya aralık verilince dışarıda kalır)
    assert_eq!(al(c, "borclular", &[("acilis_bas", "2025-03-01"), ("acilis_son", "15.03.2025")])["toplam"], 1);
    assert_eq!(al(c, "borclular", &[("acilis_bas", "2025-03-16")])["toplam"], 0);
    // Seçenekler: diğer süzgeçlere göre daralır; listeden seçilen kendi kutusunu daraltmaz, yazı daraltır
    let s = al(c, "borclular", &[("birim", "=Ankara 3. İcra Dairesi")]);
    assert_eq!(s["secenekler"]["birim"].as_array().unwrap().len(), 2, "seçilen daire diğer daireleri gizlemez");
    assert_eq!(s["secenekler"]["alacakli"], json!([{"deger": "Y FAKTORİNG A.Ş.", "etiket": "Y FAKTORİNG A.Ş.", "adet": 1}]));
    assert_eq!(s["secenekler"]["borclu"], json!([]));
    assert_eq!(s["secenekler"]["yil"], json!([{"deger": "2025", "etiket": "2025", "adet": 1}]));
    let s = al(c, "borclular", &[("birim", "ankara")]);
    assert_eq!(s["secenekler"]["birim"].as_array().unwrap().len(), 1, "yazılan metin kendi seçeneklerini daraltır");
    let s = al(c, "borclular", &[]);
    assert_eq!(s["secenekler"]["yil"][0]["deger"], "2026", "yıllar yeniden eskiye");
    assert_eq!(s["secenekler"]["borclu"].as_array().unwrap().len(), 3);
    assert_eq!(s["secenekler"]["dosya_tur"][0], json!({"deger": "İcra Dosyası", "etiket": "İcra Dosyası", "adet": 3}));
    // Birden çok seçim (satır sonuyla): herhangi birine uyan
    assert_eq!(al(c, "borclular", &[("birim", "=Ankara 3. İcra Dairesi\nİzmir 1. İcra Dairesi")])["toplam"], 4);
    assert_eq!(al(c, "borclular", &[("borclu", "=AHMET YILMAZ\nIŞIL ÇİÇEK")])["toplam"], 2);
    assert_eq!(al(c, "borclular", &[("dosya_tur", "MTS\nİcra Dosyası"), ("yil", "2025\n2026")])["toplam"], 4);
    assert_eq!(al(c, "borclular", &[("yil", "2025\n2024")])["toplam"], 1);
    let s = al(c, "borclular", &[("alacakli", "=Y FAKTORİNG A.Ş.\nX BANKASI A.Ş.")]);
    assert_eq!((&s["toplam"], &s["dosya_sayisi"]), (&json!(3), &json!(2)));
    assert_eq!(s["secenekler"]["alacakli"].as_array().unwrap().len(), 2, "seçilenler kendi listesini daraltmaz");
    assert_eq!(al(c, "borclular", &[("kesinlesme", "-\nkesinlesme_bekliyor")])["toplam"], al(c, "borclular", &[])["toplam"]);
    assert_eq!(al(c, "borclular", &[("mazbata", "var\nyok")])["toplam"], 1, "mazbata süzgeci tebligatı olanlar");

    // Elle itiraz ve elle kesinleşme değeri; geçmiş
    gonder(c, "itiraz", json!({"bag": ahmet_bag, "edildi": true, "tarih": "2026-10-08"})).unwrap();
    let a = al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1].clone();
    assert_eq!((&a["kesinlesme"], &a["asama_metni"], &a["itiraz_tarihi"]), (&json!("İtiraz"), &json!("İtiraz (08.10.2026)"), &json!("2026-10-08")));
    gonder(c, "itiraz", json!({"bag": ahmet_bag, "edildi": false})).unwrap();
    assert!(gonder(c, "kesinlesme_elle", json!({"bag": ahmet_bag, "durum": "kesinlesti"})).is_err());
    gonder(c, "kesinlesme_elle", json!({"bag": ahmet_bag, "durum": "konkordato"})).unwrap();
    assert_eq!(al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1]["kesinlesme"], "Konkordato");
    gonder(c, "hesapla", json!({})).unwrap();
    assert_eq!(al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1]["kesinlesme"], "Konkordato", "hesap elle girileni ezmez");
    // Tehir-i icra: elle girilir, hesap ezmez, takip aşaması "Durduruldu"
    gonder(c, "kesinlesme_elle", json!({"bag": ahmet_bag, "durum": "tehiri_icra"})).unwrap();
    gonder(c, "hesapla", json!({})).unwrap();
    let a = al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1].clone();
    assert_eq!(a["kesinlesme"], "Tehir-i İcra", "hesap elle girilen tehir-i icrayı ezmez");
    assert!(a["asama_metni"].as_str().unwrap().starts_with("Durduruldu"), "{}", a["asama_metni"]);
    gonder(c, "kesinlesme_elle", json!({"bag": ahmet_bag, "durum": "konkordato"})).unwrap();
    // Seçili dosyalar: yalnız onlar hesaplanır; süzgeçteki bütün dosya kimlikleri tek istekle
    assert_eq!(gonder(c, "hesapla", json!({"dosyalar": [d1]})).unwrap().unwrap()["dosya_sayisi"], 1);
    assert!(gonder(c, "hesapla", json!({"dosyalar": ["x"]})).is_err());
    let idler = al(c, "dosya_kimlikleri", &[]);
    let toplam = al(c, "borclular", &[("boyut", "500")])["dosya_sayisi"].clone();
    assert_eq!(json!(idler.as_array().unwrap().len()), toplam, "kimlik listesi listedeki dosya sayısıyla aynı");
    assert!(idler.as_array().unwrap().contains(&json!(d1)));
    gonder(c, "kesinlesme_elle", json!({"bag": ahmet_bag, "durum": ""})).unwrap();
    assert!(al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1]["kesinlesme"].as_str().unwrap().starts_with("Kesinleşme Bekliyor"));
    // Elle kesinleşme günü: gün geldiyse Kesinleşti; hesap ezmez; konkordato yerine geçer; boş gönderilince hesaba döner
    gonder(c, "kesinlesme_elle", json!({"bag": ahmet_bag, "durum": "konkordato"})).unwrap();
    let r = gonder(c, "kesinlesme_tarihi", json!({"bag": ahmet_bag, "tarih": "2026-10-27"})).unwrap().unwrap();
    assert_eq!(r["kesinlesme"], "Kesinleşti (27.10.2026)");
    gonder(c, "hesapla", json!({})).unwrap();
    let a = al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1].clone();
    assert_eq!((&a["kesinlesme"], &a["kesinlesme_elle_tarihi"], &a["asama_metni"]),
               (&json!("Kesinleşti (27.10.2026)"), &json!("2026-10-27"), &json!("Kesinleşti (27.10.2026)")), "hesap elle günü ezmez");
    assert!(gonder(c, "kesinlesme_tarihi", json!({"bag": ahmet_bag, "tarih": "2099-01-01"})).is_err());
    assert_eq!(gonder(c, "kesinlesme_tarihi", json!({"bag": ahmet_bag, "tarih": "2027-03-01"})).unwrap().unwrap()["kesinlesme"],
               "Kesinleşme Bekliyor (01.03.2027)", "günü gelmemiş");
    gonder(c, "kesinlesme_tarihi", json!({"bag": ahmet_bag, "tarih": null})).unwrap();
    let a = al(c, "dosya", &[("id", &d1.to_string())])["taraflar"][1].clone();
    assert!(a["kesinlesme"].as_str().unwrap().starts_with("Kesinleşme Bekliyor") && a["kesinlesme_elle_tarihi"].is_null(), "{a}");
    assert!(gonder(c, "itiraz", json!({"bag": 999999, "edildi": true})).is_err());
    gonder(c, "islem_durumu", json!({"dosya": d1, "durum": "beklemede", "notu": "müvekkil bekleniyor", "bekleme_bitis": "01/12/2026"})).unwrap();
    assert!(gonder(c, "islem_durumu", json!({"dosya": d1, "durum": "olmaz"})).is_err());
    let d = al(c, "dosya", &[("id", &d1.to_string())]);
    assert_eq!((&d["kunye"]["islem_durumu_etiket"], &d["kunye"]["bekleme_bitis"]), (&json!("Beklemede"), &json!("2026-12-01")));
    let gecmis = al(c, "gecmis", &[("dosya", &d1.to_string())]);
    let gecmis = gecmis.as_array().unwrap();
    assert_eq!(gecmis[0]["tur_etiket"], "İşlem durumu");
    assert!(gecmis.iter().any(|o| o["kaynak"] == "elle" && o["yeni"] == "Konkordato" && o["taraf"] == "AHMET YILMAZ"));
    assert!(gecmis.iter().any(|o| o["tur"] == "kesinlesme" && o["yeni"] == "İtiraz" && o["kaynak_etiket"] == "Hesap"));

    // Süre silinince yeniden hesaplanır
    gonder(c, "kural_sil", json!({"id": ozel})).unwrap();
    assert_eq!(al(c, "dosya", &[("id", &d1.to_string())])["takip"]["kesinlesme_suresi_gun"], 7);

    // Talimat dosyası: kesinleşme süzgeçte ayrı değer, tebligatlarda "kesinleşme yok", panelde süre yok
    let bilinmeyen_once = al(c, "kurallar", &[])["takip_turu_bilinmeyen"].clone();
    let (dtl, _) = dosya_kunyesi_kaydet(
        c,
        &json!({"dosyaId": "t", "dosyaNo": "2026/900", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 1, "dosyaTur": "Talimat Dosyası",
                "birimAdi": "İzmir 1. İcra Dairesi", "birimId": 1001}),
        Some(YargiTuru::Icra.kod()),
    )
    .unwrap();
    kayit::dosya_taraf_kaydet(c, dtl, &[json!({"adi": "VELİ KARA", "rol": "Borçlu", "kisiKurum": "Kişi"})], &sessiz).unwrap();
    let tbag: i64 = c.query_one("SELECT id FROM dosya_taraf WHERE dosya_id = $1", &[&dtl]).unwrap().get(0);
    c.execute(
        "INSERT INTO tebligat_barkod (dosya_id, birim_evrak_no, tebligat_turu, borclu_id, evrak_aciklama, ptt_durumu)
         VALUES ($1, 2, 'Kıymet Takdiri Raporu', $2, 'Normal Tebligat[BORÇLU VELİ KARA]', 'TESLİM EDİLDİ')",
        &[&dtl, &tbag],
    )
    .unwrap();
    let k = al(c, "borclular", &[("kesinlesme", "talimat")]);
    assert_eq!((&k["toplam"], &k["satirlar"][0]["dosya"], &k["satirlar"][0]["talimat"]), (&json!(1), &json!(dtl), &json!(true)));
    let t0 = &k["satirlar"][0]["tebligatlar"][0];
    assert_eq!((&t0["kesinlesme"], &t0["kesinlesme_yok"], &t0["kesinlesme_neden"]), (&json!(""), &json!(true), &json!("Talimat dosyasında kesinleşme yok")));
    let secenek = al(c, "borclular", &[])["secenekler"]["kesinlesme"].clone();
    assert!(secenek.as_array().unwrap().iter().any(|o| o["deger"] == "talimat" && o["etiket"] == "Talimat dosyası (kesinleşme yok)"), "{secenek}");
    assert_eq!(al(c, "borclular", &[("kesinlesme", "-"), ("dosya_no", "=2026/900")])["toplam"], 0, "talimat 'henüz hesaplanmadı' sayılmaz");
    let p = al(c, "dosya", &[("id", &dtl.to_string())]);
    assert_eq!((&p["kunye"]["talimat"], &p["takip"]["kesinlesme_suresi_gun"], &p["takip"]["kesinlesme_yok"]), (&json!(true), &Value::Null, &json!("Talimat dosyasında kesinleşme yok")));
    assert_eq!(al(c, "kurallar", &[])["takip_turu_bilinmeyen"], bilinmeyen_once, "talimatın takip türü bilinmeyen sayılmaz");

    // E-tebliğ mazbatası (dosya içinden, UYAP'sız): barkodla; barkod tutmazsa muhatap + gün; o da yoksa seçim
    let (dz, _) = dosya_kunyesi_kaydet(
        c,
        &json!({"dosyaId": "z", "dosyaNo": "2026/77", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
                "birimAdi": "İzmir 7. İcra Dairesi", "birimId": "1004963", "dosyaAcilisTarihi": "01.01.2026"}),
        Some(YargiTuru::Icra.kod()),
    )
    .unwrap();
    for (no, barkod, aciklama, gun) in [
        (10, "5003049769049", "Elektronik Tebligat[ÜÇÜNCÜ ŞAHIS ALİ VELİ]", "2026-08-27"),
        (11, "5003049760000", "Elektronik Tebligat[ÜÇÜNCÜ ŞAHIS AYŞE KARA]", "2026-08-27"),
    ] {
        c.execute(
            "INSERT INTO tebligat_barkod (dosya_id, birim_evrak_no, tebligat_turu, evrak_aciklama, barkod, evrak_gunu, elektronik_tebligat)
             VALUES ($1, $2, 'Haciz İhbarnamesi', $3, $4, $5::text::date, true)",
            &[&dz, &no, &aciklama, &barkod, &gun],
        )
        .unwrap();
    }
    let mazbata = |c: &mut postgres::Client, barkod: &str, secilen: Option<i64>| {
        let mut g = json!({"birim_id": "1004963", "dosya_no": "2026/77", "dosya_tur_kod": 35, "belge": "Kapalı E-Tebliğ Mazbatası 16/09/2026",
                           "metin": tests_ortak::e_mazbata_ornegi(barkod)});
        if let Some(t) = secilen { g["tebligat"] = json!(t); }
        gonder(c, "mazbata_isle", g).unwrap().unwrap()
    };
    let r = mazbata(c, "5003049769049", None);
    assert_eq!((&r["islendi"], &r["eslesme"], &r["tebligat"]["evrak_no"]), (&json!(true), &json!("barkod"), &json!(10)));
    let (var, ac): (bool, String) = c.query_one("SELECT tebligat_mazbatasi_var, tebligat_mazbatasi_aciklama FROM tebligat_barkod WHERE dosya_id = $1 AND birim_evrak_no = 10", &[&dz]).map(|s| (s.get(0), s.get(1))).unwrap();
    assert!(var && ac.starts_with("Kapalı E-Tebliğ Mazbatası 16/09/2026 - Barkod Numarası: 5003049769049") && ac.contains("okundu sayıldı"), "{ac}");
    assert!(teb::kendi_mazbatasi_dondu_mu("5003049769049", var, &ac), "hesap mazbatayı barkodla tanır");
    // Barkod tutmuyor: aynı gün + muhatap (ALİ VELİ) → evrak 10; açıklamada tebligatın kendi barkodu
    c.execute("UPDATE tebligat_barkod SET tebligat_mazbatasi_var = false, tebligat_mazbatasi_aciklama = '' WHERE dosya_id = $1", &[&dz]).unwrap();
    let r = mazbata(c, "9999999999999", None);
    assert_eq!((&r["eslesme"], &r["tebligat"]["evrak_no"]), (&json!("muhatap_tarih"), &json!(10)));
    let ac: String = c.query_one("SELECT tebligat_mazbatasi_aciklama FROM tebligat_barkod WHERE dosya_id = $1 AND birim_evrak_no = 10", &[&dz]).unwrap().get(0);
    assert!(ac.contains("Barkod Numarası: 5003049769049 (mazbatadaki barkod 9999999999999)"), "{ac}");
    // Muhatap da uymuyor: tahmin yok, adaylar döner; kullanıcı seçince işlenir
    c.execute("UPDATE tebligat_barkod SET evrak_aciklama = 'Elektronik Tebligat[ÜÇÜNCÜ ŞAHIS BAŞKA BİRİ]' WHERE dosya_id = $1 AND birim_evrak_no = 10", &[&dz]).unwrap();
    let r = mazbata(c, "9999999999999", None);
    assert_eq!((&r["secim_gerekli"], r["adaylar"].as_array().unwrap().len()), (&json!(true), 2));
    let t11: i64 = c.query_one("SELECT id FROM tebligat_barkod WHERE dosya_id = $1 AND birim_evrak_no = 11", &[&dz]).unwrap().get(0);
    let r = mazbata(c, "9999999999999", Some(t11));
    assert_eq!((&r["eslesme"], &r["tebligat"]["evrak_no"]), (&json!("secim"), &json!(11)));
    assert!(gonder(c, "mazbata_isle", json!({"birim_id": "1004963", "dosya_no": "2026/999", "metin": []})).unwrap_err().contains("2026/999"));

    // Tebligat grupları: eski ham tür → sabit tür + zarf içeriği; muhatap alanlara; tanınmayan ham kalır
    for (no, tur, aciklama) in [
        (20, "TAŞINMAZSATIŞ İLANI", "Normal Tebligat[BORÇLU AHMET YILMAZ]"),
        (21, "4-5 ÖRNEK İCRA EMRİ VE İLAM SURETİ", "Normal Tebligat[Vekil HÜSEYİN KAYA]"),
        (22, "Vekillikten Çekilme Dilekçesi", "Normal Tebligat[ALACAKLI X]"),
        (23, "Haciz İhbarnamesi", "Elektronik Tebligat[ÜÇÜNCÜ ŞAHIS SALİH GÜNDÜZ]"),
    ] {
        c.execute("INSERT INTO tebligat_barkod (dosya_id, birim_evrak_no, tebligat_turu, evrak_aciklama) VALUES ($1, $2, $3, $4)", &[&dz, &no, &tur, &aciklama]).unwrap();
    }
    let n = tebligat_gruplarini_uygula(c, chrono::Local::now().date_naive(), &|_| {}).unwrap();
    assert!(n >= 3, "{n}");
    let oku = |c: &mut postgres::Client, no: i32| -> (String, String, String, String) {
        c.query_one("SELECT tebligat_turu, zarf_icerigi, muhatap_adi, muhatap_turu FROM tebligat_barkod WHERE dosya_id = $1 AND birim_evrak_no = $2", &[&dz, &no])
            .map(|s| (s.get(0), s.get(1), s.get(2), s.get(3))).unwrap()
    };
    assert_eq!(oku(c, 20), ("Satış İlanı".into(), "TAŞINMAZSATIŞ İLANI".into(), "AHMET YILMAZ".into(), "borclu".into()));
    assert_eq!(oku(c, 21).0, "Ödeme Emri", "ilamlı icra emri ödeme emri grubunda");
    assert_eq!(oku(c, 22).0, "Vekillikten Çekilme Dilekçesi", "tanınmayan ham tür kalır (Tanınmayan türler)");
    assert_eq!((oku(c, 23).2.as_str(), oku(c, 23).3.as_str()), ("SALİH GÜNDÜZ", "ucuncu"));
    assert_eq!(tebligat_gruplarini_uygula(c, chrono::Local::now().date_naive(), &|_| {}).unwrap(), 0, "ikinci kez değişiklik yok");
    // Kullanıcının seçtiği tür (kategori) ham sayılmaz, ezilmez
    c.execute("INSERT INTO tebligat_tur_kategorisi (ad) VALUES ('Vekillikten Çekilme') ON CONFLICT DO NOTHING", &[]).unwrap();
    c.execute("UPDATE tebligat_barkod SET tebligat_turu = 'Vekillikten Çekilme' WHERE dosya_id = $1 AND birim_evrak_no = 22", &[&dz]).unwrap();
    tebligat_gruplarini_uygula(c, chrono::Local::now().date_naive(), &|_| {}).unwrap();
    assert_eq!(oku(c, 22).0, "Vekillikten Çekilme");
    // 89 sırası: belgede yoksa "?"; kullanıcı girer; listede Grup ve 89 süzgeçleri
    let t23: i64 = c.query_one("SELECT id FROM tebligat_barkod WHERE dosya_id = $1 AND birim_evrak_no = 23", &[&dz]).unwrap().get(0);
    let l = al(c, "tebligatlar", &[("dosya_no", "=2026/77"), ("haciz", "?")]);
    assert!(l["satirlar"].as_array().unwrap().iter().any(|x| x["id"] == t23), "{l}");
    assert!(gonder(c, "haciz_sirasi", json!({"tebligat": t23, "sira": 4})).is_err());
    gonder(c, "haciz_sirasi", json!({"tebligat": t23, "sira": 2})).unwrap();
    let l = al(c, "tebligatlar", &[("dosya_no", "=2026/77"), ("haciz", "2")]);
    assert_eq!((&l["toplam"], &l["satirlar"][0]["haciz_sirasi"], &l["satirlar"][0]["grup"]), (&json!(1), &json!(2), &json!("Haciz İhbarnamesi (89)")));
    assert_eq!(al(c, "tebligatlar", &[("dosya_no", "=2026/77"), ("grup", "Satış İlanı")])["toplam"], 1);
    let elle: bool = c.query_one("SELECT haciz_sirasi_elle FROM tebligat_barkod WHERE id = $1", &[&t23]).unwrap().get(0);
    assert!(elle);
    c.execute("DELETE FROM dosya WHERE id = $1", &[&dz]).unwrap();

    c.batch_execute("DELETE FROM dosya; DELETE FROM taraf; DELETE FROM vekil; DELETE FROM birim; DELETE FROM kesinlesme_kurali").unwrap();
}

/// Senaryo ve birim testlerinin ortak örnekleri.
#[cfg(test)]
mod tests_ortak {
    // Canlıda görülen "Kapalı E-Tebliğ Mazbatası" yazı katmanı (20.11.2026; kişi ve hesap bilgileri değiştirildi)
    pub fn e_mazbata_ornegi(barkod: &str) -> Vec<String> {
        [
            "7. İcra Dairesi", "Dosya No:", " ", "2026/77 İcra", "No:", "Taahhütlü", "Adı ve Soyadı:",
            "[11111-22222-33333] UETS Hesap Sahibi: ALİ VELİ", "89/1. Haciz ihbarnamesi vardır.", "İZMİR", "T.C.",
            "Üçüncü Şahıs ALİ VELİ", "Mühür ve İmza", "Vekili", " ", ":", "BU ZARFTA İcra Daireleri Haciz Tebliğ Yazısı VARDIR.",
            "Örnek No: 25", "Tarih", " ", "Açıklama", "27/08/2026 16:29", " ", "Muhatap hesabına teslim edilmek üzere UETS",
            "tarafından teslim alındı.", "27/08/2026 16:29", " ", "Tebligat alıcı için ayrılmış tebligat alanına (hesabına)",
            "başarılı bir şekilde konuldu.", "27/08/2026 19:56", " ", "Tebligat, alıcısı tarafından açıldı.", "01/09/2026",
            "Tebligat, alıcının hesabına iletilmesine müteakip", "mevzuat gereği belirlenen süre sonunda otomatik", "olarak okundu sayıldı.",
            "E-TEBLİĞ MAZBATASI", "Karar No:",
        ]
        .iter()
        .map(|x| x.to_string())
        .chain([format!("*{barkod}*"), "Yukarıda Belirtilen Tebliğ Bilgileri … Sorgu Sonuçlarıdır.".to_string()])
        .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::tests_ortak::e_mazbata_ornegi;

    #[test]
    fn e_mazbata_cozumleme() {
        let g = |y, a, d| NaiveDate::from_ymd_opt(y, a, d).unwrap();
        let m = e_mazbata_coz(&e_mazbata_ornegi("5003049769049"));
        assert_eq!(m.barkod.as_deref(), Some("5003049769049"));
        assert_eq!(m.hesap_sahibi, "ALİ VELİ");
        assert_eq!(m.ilk_olay, Some(g(2026, 8, 27)));
        let (son, metin) = m.son_olay.unwrap();
        assert_eq!(son, g(2026, 9, 1));
        assert!(metin.contains("okundu sayıldı"), "{metin}");
        assert_eq!(e_mazbata_coz(&["yalnız yazı".to_string()]), EMazbata::default());
    }

    use super::*;

    #[test]
    fn yol_ve_tarih() {
        assert!(is_path("__cu__/veri/ozet") && is_path("/__cu__/veri/borclular"));
        assert!(!is_path("__cu__/tema") && !is_path("main/avukat/x.ajx"));
        assert_eq!(gun_coz(&json!("2026-10-16")).unwrap(), NaiveDate::from_ymd_opt(2026, 10, 16));
        assert_eq!(gun_coz(&json!("16.10.2026")).unwrap(), NaiveDate::from_ymd_opt(2026, 10, 16));
        assert_eq!(gun_coz(&json!("")).unwrap(), None);
        assert_eq!(gun_coz(&Value::Null).unwrap(), None);
        assert!(gun_coz(&json!("olmaz")).is_err() && gun_coz(&json!(5)).is_err());
        assert_eq!(gun(NaiveDate::from_ymd_opt(2026, 1, 5)), json!("2026-01-05"));
    }
}

/// Arayüz önizlemesi: yerel veri uçlarını (`/__cu__/veri/<uç>`) büro veritabanı yedeğinin GEÇİCİ KOPYASINDAN yanıtlayan
/// küçük sunucu. Canlı veritabanına ve UYAP'a dokunmaz; arayüz değişikliklerini gerçek veriyle görmek içindir
/// (tarayıcı tarafı: `araclar/icra_onizleme.py`). Kopyayı açma yolu: docs/claude-notlar/hafiza/buro-db-inceleme.md.
///   `CU_KOPYA_PG`      = "host=127.0.0.1 port=54555 user=postgres dbname=kopya" (yalnız geçici kopya kabul edilir)
///   `CU_ONIZLEME_PORT` = dinlenecek kapı (varsayılan 8899)
///   `CU_ONIZLEME_SN`   = en çok kaç saniye açık kalır (varsayılan 900); `GET /dur` hemen kapatır.
/// Bekleyen şemalar KOPYAYA uygulanır; yazma uçları da kopyaya yazar.
/// `cargo test --lib icra_api::onizleme::sunucu -- --ignored --nocapture`
#[cfg(test)]
mod onizleme {
    use super::*;
    use std::io::{Read, Write};
    use std::time::{Duration, Instant};

    fn yaz(akis: &mut std::net::TcpStream, kod: u16, v: &Value) {
        let govde = v.to_string();
        let bas = format!(
            "HTTP/1.1 {kod} OK\r\nContent-Type: application/json; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            govde.len()
        );
        let _ = akis.write_all(bas.as_bytes());
        let _ = akis.write_all(govde.as_bytes());
        let _ = akis.flush();
    }

    #[test]
    #[ignore]
    fn sunucu() {
        let url = std::env::var("CU_KOPYA_PG").expect("CU_KOPYA_PG verilmeli");
        assert!(url.contains("dbname=kopya"), "yalnız geçici kopyaya bağlanılır");
        let mut c = postgres::Client::connect(&url, postgres::NoTls).unwrap();
        println!("uygulanan şema sayısı: {}", crate::veritabani::sema_uygula(&mut c).unwrap());
        // Program açılışındaki yerel hazırlık (`veritabani::baslat`): vekil rolleri ve dosya bağları bir kez hesaplanır.
        println!("rol / bağ geri doldurma: {}", crate::icra_bag::gerekirse_geri_doldur(&mut c).unwrap().is_some());
        let kapi: u16 = std::env::var("CU_ONIZLEME_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8899);
        let sure: u64 = std::env::var("CU_ONIZLEME_SN").ok().and_then(|p| p.parse().ok()).unwrap_or(900);
        sun(&mut c, kapi, sure, None);
    }

    fn yaz_ham(akis: &mut std::net::TcpStream, kod: u16, tur: &str, govde: &[u8]) {
        let bas = format!(
            "HTTP/1.1 {kod} OK\r\nContent-Type: {tur}\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n",
            govde.len()
        );
        let _ = akis.write_all(bas.as_bytes());
        let _ = akis.write_all(govde);
        let _ = akis.flush();
    }

    /// İstek döngüsü. `hesap` verilirse sayfa da sunulur (`/` → `araclar/dava_onizleme.html`, `/e/<ad>` → enjekte
    /// dosyası), İş Listesi ve dava uçları (`/__cu__/veri/is/…`) bu hesapla yanıtlanır, UYAP'a giden uçlar
    /// (`/__uyap_agent__/…`) hiçbir şey başlatmaz.
    fn sun(c: &mut postgres::Client, kapi: u16, sure: u64, hesap: Option<&str>) {
        let dinleyici = std::net::TcpListener::bind(("127.0.0.1", kapi)).unwrap();
        dinleyici.set_nonblocking(true).unwrap();
        let bitis = Instant::now() + Duration::from_secs(sure);
        let kok = std::path::Path::new(env!("CARGO_MANIFEST_DIR"));
        println!("önizleme sunucusu hazır: 127.0.0.1:{kapi}");
        while Instant::now() < bitis {
            let mut akis = match dinleyici.accept() {
                Ok((a, _)) => a,
                Err(_) => {
                    std::thread::sleep(Duration::from_millis(20));
                    continue;
                }
            };
            let _ = akis.set_nonblocking(false);
            let _ = akis.set_read_timeout(Some(Duration::from_secs(5)));
            let (mut tampon, mut parca) = (Vec::new(), [0u8; 8192]);
            let bas_sonu = loop {
                match akis.read(&mut parca) {
                    Ok(0) | Err(_) => break None,
                    Ok(n) => {
                        tampon.extend_from_slice(&parca[..n]);
                        if let Some(i) = tampon.windows(4).position(|w| w == b"\r\n\r\n") {
                            break Some(i + 4);
                        }
                    }
                }
            };
            let Some(bas_sonu) = bas_sonu else { continue };
            let bas = String::from_utf8_lossy(&tampon[..bas_sonu]).to_string();
            let uzunluk = bas
                .lines()
                .find_map(|l| {
                    let k = l.to_ascii_lowercase();
                    k.strip_prefix("content-length:").and_then(|v| v.trim().parse::<usize>().ok())
                })
                .unwrap_or(0);
            while tampon.len() < bas_sonu + uzunluk {
                match akis.read(&mut parca) {
                    Ok(0) | Err(_) => break,
                    Ok(n) => tampon.extend_from_slice(&parca[..n]),
                }
            }
            let govde = &tampon[bas_sonu..(bas_sonu + uzunluk).min(tampon.len())];
            let mut ilk = bas.lines().next().unwrap_or("").split_whitespace();
            let (yontem, hedef) = (ilk.next().unwrap_or("").to_string(), ilk.next().unwrap_or("").to_string());
            let (yol, sorgu) = hedef.split_once('?').unwrap_or((hedef.as_str(), ""));
            if yol == "/dur" {
                yaz(&mut akis, 200, &json!({"ok": true}));
                break;
            }
            if let Some(h) = hesap {
                if yol == "/" {
                    let sayfa = std::fs::read(kok.join("araclar").join("dava_onizleme.html")).unwrap_or_default();
                    yaz_ham(&mut akis, 200, "text/html; charset=utf-8", &sayfa);
                    continue;
                }
                if let Some(ad) = yol.strip_prefix("/e/").filter(|a| !a.contains("..") && !a.contains('/') && (a.ends_with(".js") || a.ends_with(".css"))) {
                    let tur = if ad.ends_with(".js") { "text/javascript; charset=utf-8" } else { "text/css; charset=utf-8" };
                    match std::fs::read(kok.join("uyap_core").join("enjekte").join(ad)) {
                        Ok(b) => yaz_ham(&mut akis, 200, tur, &b),
                        Err(_) => yaz_ham(&mut akis, 404, "text/plain", b"yok"),
                    }
                    continue;
                }
                if let Some(uc) = yol.strip_prefix("/__uyap_agent__/") {
                    println!("UYAP ucu istendi (yanıt: başlatılmaz): {yontem} {uc}");
                    if yontem == "GET" && uc == "icra_guncelle" {
                        yaz(&mut akis, 200, &json!({"tarama": null}));
                    } else {
                        yaz(&mut akis, 409, &json!({"ok": false, "error": "Önizleme: UYAP'a istek atılmaz."}));
                    }
                    continue;
                }
                if let Some(uc) = yol.strip_prefix("/__cu__/veri/is/") {
                    let q: HashMap<String, String> = url::form_urlencoded::parse(sorgu.as_bytes()).into_owned().collect();
                    let g: Value = if govde.is_empty() { json!({}) } else { serde_json::from_slice(govde).unwrap_or_else(|_| json!({})) };
                    let (kod, v) = match crate::is_api::onizleme_dagit(c, h, &yontem, uc, &q, &g) {
                        Ok(Some(veri)) => (200, json!({"ok": true, "veri": veri})),
                        Ok(None) => (404, json!({"ok": false, "error": "Böyle bir uç yok."})),
                        Err(e) => (400, json!({"ok": false, "error": e})),
                    };
                    yaz(&mut akis, kod, &v);
                    continue;
                }
            }
            let Some(uc) = yol.strip_prefix("/__cu__/veri/") else {
                yaz(&mut akis, 404, &json!({"ok": false, "error": "Böyle bir uç yok."}));
                continue;
            };
            let q: HashMap<String, String> = url::form_urlencoded::parse(sorgu.as_bytes()).into_owned().collect();
            let g: Value = if govde.is_empty() { json!({}) } else { serde_json::from_slice(govde).unwrap_or_else(|_| json!({})) };
            let (kod, v) = match dagit(c, &yontem, uc, &q, &g) {
                Ok(Some(veri)) => (200, json!({"ok": true, "veri": veri})),
                Ok(None) => {
                    println!("bilinmeyen uç: {yontem} {uc}");
                    (404, json!({"ok": false, "error": "Böyle bir uç yok."}))
                }
                Err(e) => (400, json!({"ok": false, "error": e})),
            };
            yaz(&mut akis, kod, &v);
        }
        println!("önizleme sunucusu kapandı");
    }

    const HESAP: &str = "onizleme@buro";

    /// Dava dosya penceresinin önizlemesi (15.12.2026): UYDURMA veriyle geçici bir veritabanı kurar (kişisel veri yok,
    /// canlıya ve UYAP'a dokunmaz), bir dava ve bir icra dosyası yazar, sayfayı `araclar/dava_onizleme.html` ile sunar.
    ///   `cargo test --lib icra_api::onizleme::dava_penceresi -- --ignored --nocapture`
    /// Sonra: http://127.0.0.1:8899/?id=<dava>&sekme=oldu&ac=belgeler&tema=koyu (kimlikler çıktıda yazar).
    #[test]
    #[ignore]
    fn dava_penceresi() {
        let kok = std::env::temp_dir().join(format!("cu-onizleme-dava-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&kok);
        std::fs::create_dir_all(&kok).unwrap();
        std::env::set_var("LOCALAPPDATA", &kok);
        crate::veritabani::baslat(std::sync::Arc::new(|m: &str| println!("{m}"))).expect("geçici veritabanı");
        let mut c = crate::veritabani::baglanti().unwrap();
        let (dava, icra) = tohumla(&mut c);
        println!("dava dosyası: {dava} · icra dosyası: {icra}");
        let kapi: u16 = std::env::var("CU_ONIZLEME_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8899);
        let sure: u64 = std::env::var("CU_ONIZLEME_SN").ok().and_then(|p| p.parse().ok()).unwrap_or(900);
        sun(&mut c, kapi, sure, Some(HESAP));
        drop(c);
        let _ = std::fs::remove_dir_all(&kok);
    }

    fn tohumla(c: &mut postgres::Client) -> (i64, i64) {
        let k = crate::is_api::kisi_getir(c, HESAP).unwrap();
        c.execute("UPDATE kullanici SET ad = 'Av. Önizleme' WHERE id = $1", &[&k.id]).unwrap();
        let bugun = chrono::Local::now().date_naive();
        let gun = |n: i64| (bugun + chrono::Duration::days(n)).format("%Y-%m-%d").to_string();
        let gs = |n: i64| (bugun + chrono::Duration::days(n)).format("%d/%m/%Y").to_string();
        let bos = HashMap::new();
        let cagir = |c: &mut postgres::Client, uc: &str, g: Value| crate::dava_api::dagit(c, &k, "POST", uc, &bos, &g, bugun).unwrap().unwrap();
        let dava = cagir(c, "elle_dosya", json!({"yargi_turu": 1, "mahkeme": "Önizleme 3. Asliye Hukuk Mahkemesi", "dosya_no": "2026/88", "dava_turu": "Alacak"}))["id"]
            .as_i64()
            .unwrap();
        // UYAP'tan alınmış gibi: elle dosya işareti kalkar ("Dosyayı UYAP'tan al" düğmesi etkin).
        c.execute("UPDATE birim SET birim_id = '9990001', turu2 = '0920' WHERE id = (SELECT birim_id FROM dosya WHERE id = $1)", &[&dava]).unwrap();
        let taraf = |ad: &str, rol: &str| json!({"adi": ad, "rol": rol, "kisiKurum": "Kişi"});
        crate::icra_kayit::dosya_taraf_kaydet(c, dava, &[taraf("ÖRNEK MÜVEKKİL ANONİM ŞİRKETİ", "Davacı"), taraf("KARŞI TARAF LİMİTED ŞİRKETİ", "Davalı"),
            taraf("ÜÇÜNCÜ KİŞİ", "Dahili Davalı")], &|_: &str| {}).unwrap();
        crate::icra_kayit::dosya_ayrinti_kaydet(c, dava, &json!({"davaAcilisTuru": "0", "davaAcilisTuruStr": "Normal Dava", "davaTurleriStr": "Alacak (İtirazın İptali)",
            "ilgiliDosyaListesiStr": "Önizleme 5. İcra Dairesi 2025/1234 Esas", "birlesenDosyaListStr": "", "durusmaTarihiStr": format!("{} 10:30", gs(20)),
            "basvuruyaBirakilmaTarihiStr": ""})).unwrap();
        let ev = |no: i32, tur: &str, tip: &str, gun_once: i64| json!({"birimEvrakNo": no, "evrakId": format!("o{no}"), "tur": tur, "tip": tip,
            "onaylandigiTarih": format!("{} 10:00", gs(-gun_once)), "gonderenYerKisi": "Önizleme Mahkemesi", "ekEvrakListesi": []});
        let liste = json!({"tumEvraklar": {
            "2026/88(Hukuk Dava Dosyası)": [ev(60, "Duruşma Zaptı", "DOSYA", 5), ev(58, "Ön İnceleme Zaptı", "DOSYA", 60), ev(57, "Cevaba Cevap Dilekçesi", "GLN", 70),
                ev(55, "Cevap Dilekçesi", "GLN", 90), ev(54, "Bilirkişi Raporu", "GLN", 20), ev(53, "Kapalı Tebligat", "DOSYA", 95), ev(52, "Tahsilat Makbuzu", "DOSYA", 100),
                ev(51, "Tensip Zaptı", "DOSYA", 110)],
            "2025/9(Hukuk Dava Dosyası)": [ev(31, "Görevsizlik Kararı", "DOSYA", 130), ev(30, "Dava Dilekçesi", "GLN", 300)],
            "2025/700(Hukuk Tevzi Dosyası)": [ev(3, "Tevzi Formu", "DOSYA", 301)]}});
        crate::icra_kayit::evrak_listesi_kaydet(c, dava, &crate::icra_tebligat::evraklari_duzle(&liste)).unwrap();
        let sf = |tur: &str, ac: &str, gun_once: i64| json!({"islemYapanBirim": "Önizleme 3. Asliye Hukuk Mahkemesi", "safahatTarihiSTR": format!("{} 09:00", gs(-gun_once)),
            "safahatTuruAciklama": tur, "aciklama": ac, "safahatStatuKodAciklama": "Onaylandı", "personel": "Zabıt Kâtibi"});
        crate::icra_mali::safahat_kaydet(c, dava, &json!({"safahatlar": [sf("Duruşma Yapıldı", "Ara karar kuruldu.", 5), sf("Harç Hesaplama", "Gider avansı hesaplandı.", 6),
            sf("Masraf Hesaplama", "Bilirkişi ücreti hesaplandı.", 21), sf("Bilirkişi Raporu Geldi", "", 20), sf("Cevap Dilekçesi", "", 90), sf("Tensip", "", 110)]})).unwrap();
        cagir(c, "durusma", json!({"dosya": dava, "tarih": gun(-5), "saat": "11:00", "tur": "durusma", "durum": "yapildi", "sonuc": "Ertelendi", "ara_karar": "Bilirkişi raporuna karşı beyan için 2 hafta süre."}));
        cagir(c, "sure", json!({"dosya": dava, "baslangic": gun(-3), "elle_son_gun": gun(11), "ad": "Bilirkişi raporuna karşı beyan"}));
        // İcra dosyası (karşılaştırma): evrakı iki grupta gelse de pencere eskisi gibi tek liste gösterir.
        let kunye = json!({"dosyaId": "onz-icra", "dosyaNo": "2026/981", "dosyaDurumKod": 0, "dosyaDurum": "Açık", "dosyaTurKod": 35, "dosyaTur": "İcra Dosyası",
                           "birimAdi": "Önizleme 9. İcra Dairesi", "birimId": 99461, "dosyaAcilisTarihi": gs(-200).replace('/', ".")});
        let (icra, _) = crate::icra_veri::dosya_kunyesi_kaydet(c, &kunye, Some(crate::icra_veri::YargiTuru::Icra.kod())).unwrap();
        let il = json!({"tumEvraklar": {"2026/981(İcra Dosyası)": [ev(9, "Ödeme Emri", "DOSYA", 150)], "2026/11(Talimat Dosyası)": [ev(2, "Talimat Yazısı", "GDN", 140)]}});
        crate::icra_kayit::evrak_listesi_kaydet(c, icra, &crate::icra_tebligat::evraklari_duzle(&il)).unwrap();
        (dava, icra)
    }
}
