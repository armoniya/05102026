---
name: exe-degisim-adimlari
description: "Çalışan uyap_app.exe nasıl değiştirilir: 8800 ve büro veritabanı ancak PIN'den sonra açılır; düzgün çıkış yalnız tepsiden; soğuk yedek; explorer ile başlat"
metadata:
  type: reference
---

Canlı program `ruyap\uyap_app.exe` (HKCU Run anahtarı `CokluUyap`; üst süreç explorer). Yayın derlemesi:
`cargo build --release --bin uyap_app` → `C:\dev\target\release\uyap_app.exe` (≈5 dk).

**10.12.2026:** canlı program DOĞRUDAN `ruyap\target\release\uyap_app.exe`'den çalışıyordu (yolu her seferinde
`(Get-Process uyap_app).Path` ile bak). O zaman derleme "failed to remove file … Erişim engellendi" verir: önce çalışan
exe'yi `uyap_app.exe.yedek-<gün>` adına taşı (Windows çalışan exe'nin adını değiştirmeye izin verir), sonra derle;
artımlı derleme 15 sn sürdü. 2. ve 6. adım gerekmez.

29.11.2026'da izlenen ve çalışan sıra:

1. Süren toplu iş yok mu: `GET /__uyap_agent__/icra_guncelle` (jeton `%LOCALAPPDATA%\UyapIcra\gw_local_token`, başlık
   `x-uyap-local-token`) → `{"tarama": null}`.
2. Yeni exe'yi klasöre `uyap_app.exe.yeni` adıyla kopyala, SHA-256 karşılaştır.
3. Programı durdur. Düzgün çıkış YALNIZ tepsi menüsünden ("Çıkış" → `tepsi::cikis`); HTTP ucu yok. Kullanıcı
   kapatmıyorsa `Stop-Process -Force` (çökme gibidir; program buna dayanıklı, PostgreSQL çalışmayı sürdürür).
4. PostgreSQL'i düzgün kapat: `pg_ctl stop -D <pgdata> -m fast -w` (ikili `%LOCALAPPDATA%\UyapIcra\pgsql\bin`, veri
   `%LOCALAPPDATA%\CokluUyap\pgdata`; parola gerekmez).
5. Soğuk yedek: `tar -czf yedek/pgdata_sema<NN>_oncesi_<tarih>.tar.gz pgdata` (≈11 sn, 85 MB). Parola gerektirmeyen tek tam
   yedek yolu budur; günlük `pg_dump` yedeği gece alınır, gün içi değişiklikleri içermez.
6. Eski exe → `uyap_app.exe.yedek-<derleme günü>[-saat]`, `.yeni` → `uyap_app.exe`.
7. Başlat: `explorer.exe "<tam yol>\uyap_app.exe"` (kabuk başlatır; benim kabuğuma bağlı kalmaz).

**Tuzak:** program açılınca 8800 DİNLENMEZ, PostgreSQL de başlamaz. İkisi de `start_sharing()` içinde, yani kullanıcı
PIN'i girip paylaşımı başlatınca açılır (yalnız 8801 yerel yardımcı hemen açılır). Şema adımları da o an uygulanır. PIN'i
ben giremem: "8800 açılmadı" diye sorun arama; kullanıcıdan PIN iste, portu arka planda bekle, sonra yerel uçlarla
doğrula (UYAP isteği gerekmez; `baglar`, `haciz_istek` gibi yeni uçlar 200 dönüyorsa şema uygulanmıştır).

**Why:** bu sırayı 29.11'de koddan yeniden çıkarmak ≈20 araç çağrısı sürdü; 8800'ün girişten sonra açıldığını
bilmediğim için 150 sn boşa bekledim. Kullanıcı o sırada beklemekten sıkılıp işi bir kez kesti.
**How to apply:** exe değişimi yalnız kullanıcı isteyince; UYAP oturumunu ve paylaşımı keser, başta söyle. İlgili:
[[kaynaktan-calisiyor]], [[duzeltmeyi-dogrula]], [[buro-db-inceleme]], [[haciz-talebi-takibi]].
