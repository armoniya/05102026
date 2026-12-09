-- Günlük iş raporu (09.12.2026, kullanıcı isteği: gönderilen talebin içeriği raporda görünsün). Programdan gönderilen
-- talepte UYAP'ın hazırladığı evrakın metni (imzalanmadan önce okunan) gönderim kaydına yazılır; rapor UYAP'a istek
-- atmadan talebin içeriğini gösterir. Eski kayıtlarda ve evrak metni olmayan gönderimlerde boş kalır.
ALTER TABLE haciz_talebi_gonderim ADD COLUMN evrak_metni text NOT NULL DEFAULT '';
