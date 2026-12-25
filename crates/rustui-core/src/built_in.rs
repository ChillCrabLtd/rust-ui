//! What the framework itself says, as Apple translates it in iOS 27. An app's own
//! translations go first.

use crate::resource::{Piece, StringCatalog};

macro_rules! words {
    ($name:ident [$($language:literal)*] $($key:literal: [$($text:tt)*])*) => {
        pub(crate) static $name: StringCatalog = StringCatalog {
            languages: &[$($language),*],
            strings: &[$(($key, &[$(words!(@ $text)),*])),*],
        };
    };
    // Around a value.
    (@ ($before:literal, $after:literal)) => { &[Piece::Text($before), Piece::Argument(0), Piece::Text($after)] };
    (@ $text:literal) => { &[Piece::Text($text)] };
}

// Sorted by key.
#[rustfmt::skip]
words! {
    BUILT_IN ["en" "ar" "ca" "cs" "da" "de" "el" "es" "fi" "fr" "he" "hi" "hr" "hu" "id" "it" "ja" "ko" "nb" "nl" "pl" "pt-BR" "ro" "ru" "sk" "sl" "sv" "th" "tr" "uk" "vi" "zh-Hans" "zh-Hant"]
    "Blue": [
        "Blue" "أزرق" "Blau" "Modrá" "Blå" "Blau" "Μπλε" "Azul" "Sininen" "Bleu" "כחול" "नीला" "Plava" "Kék" "Biru" "Blu" "ブルー" "파란색" "Blå" "Blauw" "Niebieski" "Azul" "Albastru" "Синий" "Modrá" "Modra" "Blått" "สีน้ำเงิน" "Mavi" "Синій" "Lam" "蓝色" "藍色"
    ]
    "Check the spelling or try a new search.": [
        "Check the spelling or try a new search." "يرجى التحقق من التهجئة والمحاولة مرة أخرى." "Revisa l’ortografia o fes una altra cerca." "Zkontrolujte zadaný text nebo zadejte jiný." "Kontroller stavningen, eller prøv med en ny søgning." "Überprüfe die Schreibweise oder starte eine neue Suche." "Ελέγξτε την ορθογραφία ή κάντε μια νέα αναζήτηση." "Comprueba la ortografía o prueba con una nueva búsqueda." "Tarkista oikeinkirjoitus tai kokeile uutta hakua." "Vérifiez l’orthographe ou lancez une nouvelle recherche." "יש לבדוק את האיות או לנסות חיפוש חדש." "वर्तनी जाँचें या नई खोज करें।" "Provjerite pravopis ili pokušajte s novom pretragom." "Ellenőrizze a helyesírást, vagy próbálkozzon új kereséssel." "Periksa ejaan atau coba pencarian baru." "Verifica che non ci siano errori di battitura o esegui una nuova ricerca." "スペルをチェックするか、新規検索をしてみてください。" "맞춤법을 확인하거나 새로운 검색을 시도하십시오." "Kontroller stavemåten, eller prøv et annet søk." "Controleer de spelling of probeer een nieuwe zoekopdracht." "Sprawdź pisownię frazy lub użyj innej." "Verifique a ortografia ou tente uma nova busca." "Verificați ortografia sau încercați altă căutare." "Проверьте написание или\u{a0}попробуйте изменить запрос." "Skontrolujte pravopis alebo skúste vyhľadať niečo iné." "Preverite črkovanje ali izvedite novo iskanje." "Kontrollera stavningen eller försök med en ny sökning." "ตรวจสอบการสะกดหรือลองค้นหาใหม่" "Yazım denetimi yapın veya yeni bir arama deneyin." "Перевірте правопис або спробуйте новий запит." "Kiểm tra chính tả hoặc thử một tìm kiếm mới." "检查拼写或尝试新搜索词。" "檢查拼字或嘗試新的搜尋項目。"
    ]
    "Colors": [
        "Colors" "الألوان" "Colors" "Barvy" "Farver" "Farben" "Χρώματα" "Colores" "Värit" "Couleurs" "צבעים" "रंग" "Boje" "Színek" "Warna" "Colori" "カラー" "색상" "Farger" "Kleuren" "Kolory" "Cores" "Culori" "Цвета" "Farby" "Barve" "Färger" "สี" "Renkler" "Кольори" "Màu" "颜色" "顏色"
    ]
    "Delete": [
        "Delete" "حذف" "Elimina" "Smazat" "Slet" "Löschen" "Διαγραφή" "Eliminar" "Poista" "Supprimer" "מחיקה" "डिलीट करें" "Obriši" "Törlés" "Hapus" "Elimina" "削除" "삭제" "Slett" "Verwijder" "Usuń" "Apagar" "Ștergeți" "Удалить" "Vymazať" "Izbriši" "Radera" "ลบ" "Sil" "Видалити" "Xóa" "删除" "刪除"
    ]
    "Done": [
        "Done" "تم" "Fet" "Hotovo" "OK" "Fertig" "Τέλος" "OK" "Valmis" "OK" "סיום" "पूर्ण" "OK" "Kész" "Selesai" "Fine" "完了" "완료" "Ferdig" "Gereed" "Gotowe" "OK" "OK" "Готово" "Hotovo" "Dokončano" "Klar" "เสร็จสิ้น" "Bitti" "Готово" "Xong" "完成" "完成"
    ]
    "Edit": [
        "Edit" "تعديل" "Edita" "Upravit" "Rediger" "Bearbeiten" "Αλλαγές" "Editar" "Muokkaa" "Modifier" "עריכה" "संपादित करें" "Uredi" "Szerkesztés" "Edit" "Modifica" "編集" "편집" "Rediger" "Wijzig" "Edytuj" "Editar" "Editați" "Изменить" "Upraviť" "Uredi" "Ändra" "แก้ไข" "Düzenle" "Змінити" "Sửa" "编辑" "編輯"
    ]
    "Green": [
        "Green" "أخضر" "Verd" "Zelená" "Grøn" "Grün" "Πράσινο" "Verde" "Vihreä" "Vert" "ירוק" "हरा" "Zelena" "Zöld" "Hijau" "Verde" "グリーン" "초록색" "Grønn" "Groen" "Zielony" "Verde" "Verde" "Зеленый" "Zelená" "Zelena" "Grönt" "สีเขียว" "Yeşil" "Зелений" "Lục" "绿色" "綠色"
    ]
    "Grid": [
        "Grid" "شبكة" "Retícula" "Mřížka" "Net" "Gitter" "Πλέγμα" "Cuadrícula" "Ruudukko" "Grille" "רשת" "ग्रिड" "Rešetka" "Rács" "Grid" "Griglia" "グリッド" "격자" "Rutenett" "Raster" "Siatka" "Grade" "Grilă" "Сетка" "Mriežka" "Mreža" "Rutnät" "ตาราง" "Izgara" "Сітка" "Lưới" "网格" "格線"
    ]
    "No Results": [
        "No Results" "لا توجد نتائج" "Cap resultat" "Žádné výsledky" "Ingen resultater" "Keine Treffer" "Κανένα αποτέλεσμα" "Ningún resultado" "Ei tuloksia" "Aucun résultat" "אין תוצאות" "कोई परिणाम नहीं" "Bez rezultata" "Nincs találat" "Tidak Ada Hasil" "Nessun risultato" "結果なし" "결과 없음" "Ingen treff" "Niets gevonden" "Brak wyników" "Nenhum Resultado" "Niciun rezultat" "Не найдено" "Žiadne výsledky" "Ni rezultatov" "Inga träffar" "ไม่มีผลการค้นหา" "Hiç Sonuç Yok" "Немає результатів" "Không có kết quả" "无结果" "沒有結果"
    ]
    "No Results for “{}”": [
        ("No Results for “", "”") ("لا توجد نتائج للبحث \"", "\"") ("Cap resultat per a “", "”") ("Pro „", "“ nebyly nalezeny žádné výsledky") ("Ingen resultater for “", "”") ("Keine Ergebnisse für „", "“") ("Κανένα αποτέλεσμα για «", "»") ("No hay resultados para “", "”") ("Ei tuloksia haulle ”", "”") ("Aucun résultat pour «\u{a0}", "\u{a0}»") ("לא נמצאו תוצאות עם ״\u{2068}", "\u{2069}״.") ("“", "” के लिए कोई परिणाम नहीं") ("Nema rezultata za ”", "”") ("Nincs találat a következőre: „", "”") ("Tidak Ada Hasil untuk “", "”") ("Nessun risultato per “", "”") ("“", "”の検索結果なし") ("‘", "’에 대한 결과 없음") ("Ingen treff på «", "»") ("Geen resultaten voor '", "'") ("Brak wyników dla „", "”") ("Nenhum Resultado para “", "”") ("Niciun rezultat pentru „", "”") ("Нет результатов по\u{a0}запросу «", "»") ("Žiadne výsledky pre „", "“") ("Ni rezultatov za poizvedbo »", "«") ("Inga träffar för ”", "”") ("ไม่มีผลการค้นหาสำหรับ “", "”") ("“", "” için sonuç yok") ("Немає збігів для «", "»") ("Không có kết quả nào cho “", "”") ("未找到“", "”的相关结果") ("沒有「", "」的結果")
    ]
    "OK": [
        "OK" "موافق" "OK" "OK" "OK" "OK" "ΟΚ" "OK" "OK" "OK" "אישור" "ठीक" "OK" "OK" "OKE" "OK" "OK" "확인" "OK" "OK" "OK" "OK" "OK" "ОК" "OK" "V redu" "OK" "ตกลง" "Tamam" "OK" "OK" "好" "好"
    ]
    "Opacity": [
        "Opacity" "معدل التعتيم" "Opacitat" "Neprůhlednost" "Opacitet" "Deckkraft" "Αδιαφάνεια" "Opacidad" "Peittävyys" "Opacité" "אטימות" "अपारदर्शिता" "Neprozirnost" "Átlátszatlanság" "Opasitas" "Opacità" "不透明度" "불투명도" "Opasitet" "Ondoorzichtigheid" "Krycie" "Opacidade" "Opacitate" "Непрозрачность" "Nepriehľadnosť" "Neprosojnost" "Opacitet" "ความทึบ" "Opaklık" "Непрозорість" "Độ mờ" "不透明度" "不透明度"
    ]
    "Red": [
        "Red" "أحمر" "Vermell" "Červená" "Rød" "Rot" "Κόκκινο" "Rojo" "Punainen" "Rouge" "אדום" "लाल" "Crvena" "Vörös" "Merah" "Rosso" "レッド" "빨간색" "Rød" "Rood" "Czerwony" "Vermelho" "Roșu" "Красный" "Červená" "Rdeča" "Rött" "สีแดง" "Kırmızı" "Червоний" "Đỏ" "红色" "紅色"
    ]
    "Search": [
        "Search" "بحث" "Cerca" "Hledat" "Søg" "Suchen" "Αναζήτηση" "Buscar" "Haku" "Recherche" "חיפוש" "खोजें" "Pretraga" "Keresés" "Cari" "Cerca" "検索" "검색" "Søk" "Zoek" "Szukaj" "Buscar" "Căutare" "Поиск" "Vyhľadať" "Iskanje" "Sök" "ค้นหา" "Arayın" "Пошук" "Tìm kiếm" "搜索" "搜尋"
    ]
    "Share…": [
        "Share…" "مشاركة…" "Comparteix…" "Sdílet…" "Del…" "Teilen\u{a0}…" "Κοινή χρήση…" "Compartir…" "Jaa…" "Partager…" "שיתוף…" "शेयर करें…" "Dijeli…" "Megosztás…" "Bagikan…" "Condividi…" "共有…" "공유…" "Del…" "Deel…" "Udostępnij…" "Compartilhar…" "Partajați…" "Поделиться…" "Zdieľať…" "Deli\u{a0}…" "Dela…" "แชร์…" "Paylaş…" "Поширити…" "Chia sẻ…" "共享…" "分享⋯"
    ]
    "Sliders": [
        "Sliders" "أشرطة تمرير" "Reguladors" "Jezdce" "Mærker" "Regler" "Ρυθμιστικά" "Reguladores" "Liukusäätimet" "Curseurs" "מחוונים" "स्लाइडर्स" "Kliznici" "Csúszkák" "Penggeser" "Cursori" "スライダ" "슬라이더" "Skyveknapper" "Schuifbalken" "Suwaki" "Controles" "Glisoare" "Слайдеры" "Posuvníky" "Drsniki" "Reglage" "แถบเลื่อน" "Sürgüler" "Бігунці" "Thanh trượt" "滑块" "滑桿"
    ]
    "Time": [
        "Time" "الوقت" "Hora" "Čas" "Klokkeslæt" "Zeit" "Ώρα" "Hora" "Aika" "Heure" "שעה" "समय" "Vrijeme" "Idő" "Waktu" "Ora" "時刻" "시간" "Klokkeslett" "Tijd" "Czas" "Horário" "Ora" "Время" "Čas" "Čas" "Tid" "เวลา" "Saat" "Час" "Thời gian" "时间" "時間"
    ]
    "Today": [
        "Today" "اليوم" "Avui" "Dnes" "I dag" "Heute" "Σήμερα" "Hoy" "Tänään" "Aujourd’hui" "היום" "आज" "Danas" "Ma" "Hari ini" "Oggi" "今日" "오늘" "I dag" "Vandaag" "Dziś" "Hoje" "Astăzi" "Сегодня" "Dnes" "Danes" "Idag" "วันนี้" "Bugün" "Сьогодні" "Hôm nay" "今天" "今天"
    ]
}

// What is only spoken. Unlike `BUILT_IN` it does not translate an app's own text.
// Sorted by key.
#[rustfmt::skip]
words! {
    SPOKEN ["en" "ar" "ca" "cs" "da" "de" "el" "es" "fi" "fr" "he" "hi" "hr" "hu" "id" "it" "ja" "ko" "nb" "nl" "pl" "pt-BR" "ro" "ru" "sk" "sl" "sv" "th" "tr" "uk" "vi" "zh-Hans" "zh-Hant"]
    "Account": [
        "Account" "حساب" "Compte" "Účet" "Konto" "Account" "Λογαριασμός" "Cuenta" "Tili" "Compte" "חשבון" "खाता" "Račun" "Fiók" "Akun" "Account" "アカウント" "계정" "Konto" "Account" "Konto" "Conta" "Cont" "Учетная запись" "Účet" "Račun" "Konto" "บัญชี" "Hesap" "Обліковий запис" "Tài khoản" "账户" "帳號"
    ]
    "Activate to dismiss pop-up window.": [
        "Activate to dismiss pop-up window." "يجب التنشيط لاستبعاد النافذة المنبثقة." "Activa per tancar la finestra emergent." "Aktivací zavřete vyskakovací okno." "Aktiver for at afvise lokalmenuvindue." "Aktivieren, um das Einblendfenster zu schließen." "Ενεργοποίηση για απόρριψη αναδυόμενη παράθυρου." "Actívalo para cerrar la ventana emergente." "Sulje ponnahdusikkuna aktivoimalla." "Activez pour fermer le pop-up." "יש להפעיל כדי לסגור את החלון הקופצני." "पॉप-अप विंडो ख़ारिज करने के लिए सक्रिय करें।" "Aktivirajte za otpuštanje skočnog prozora." "Aktiválja a felugró ablak bezárásához." "Aktifkan untuk menutup jendela pop-up." "Attiva per chiudere la finestra a comparsa." "ポップアップウインドウを閉じるには、アクティベートします。" "팝업 윈도우를 닫으려면 활성화하십시오." "Aktiver for å lukke popupvinduet." "Activeer om pop‑upvenster te sluiten." "Aktywuj, aby zamknąć okno wyskakujące." "Ative para descartar a janela pop‑up." "Activați pentru a închide fereastra pop‑up." "Активируйте, чтобы закрыть всплывающее окно." "Aktivovaním zrušíte vyskakovacie okno." "Aktivirajte, da opustite pojavno okno." "Aktivera om du vill avfärda popupfönstret." "เลือกเพื่อปิดทิ้งหน้าต่างที่แสดงขึ้น" "Açılır pencereyi kapatmak için etkinleştirin." "Активуйте, щоб прибрати спливне вікно." "Kích hoạt để bỏ qua cửa sổ bật lên." "激活以关闭弹出式窗口。" "啟用來關閉彈出式視窗。"
    ]
    "Add": [
        "Add" "إضافة" "Afegeix" "Přidat" "Tilføj" "Hinzufügen" "Προσθήκη" "Añadir" "Lisää" "Ajouter" "הוספה" "जोड़ें" "Dodaj" "Hozzáadás" "Tambah" "Aggiungi" "追加" "추가" "Legg til" "Voeg toe" "Dodaj" "Adicionar" "Adăugare" "Добавить" "Pridať" "Dodaj" "Lägg till" "เพิ่ม" "Ekle" "Додати" "Thêm" "添加" "加號"
    ]
    "Attachments": [
        "Attachments" "مرفقات" "Adjunts" "Přílohy" "Bilag" "Anhänge" "Συνημμένα" "Archivos adjuntos" "Liitteet" "Pièces jointes" "קבצים מצורפים" "अटैचमेंट" "Privitci" "Mellékletek" "Lampiran" "Allegati" "添付ファイル" "첨부 파일" "Vedlegg" "Bijlagen" "Załączniki" "Anexos" "Fișiere atașate" "Вложения" "Prílohy" "Priloge" "Bilagor" "ไฟล์แนบ" "İlişikler" "Вкладення" "Tệp đính kèm" "附件" "迴紋針"
    ]
    "Back": [
        "Back" "الخلف" "Enrere" "Zpět" "Tilbage" "Zurück" "Πίσω" "Retroceder" "Taaksepäin" "Retour" "אחורה" "वापस" "Natrag" "Vissza" "Kembali" "Indietro" "戻る" "뒤로" "Tilbake" "Vorige" "Wróć" "Voltar" "Înapoi" "Назад" "Späť" "Nazaj" "Tillbaka" "ย้อนกลับ" "Geri" "Назад" "Quay lại" "返回" "返回"
    ]
    "Bookmark": [
        "Bookmark" "إشارة مرجعية" "Marcador" "Záložka" "Bogmærke" "Lesezeichen" "Σελιδοδείκτης" "Marcador" "Kirjanmerkki" "Signet" "סימניה" "बुकमार्क" "Knjižna oznaka" "Könyvjelző" "Penanda" "Segnalibro" "ブックマーク" "북마크" "Bokmerke" "Bladwijzer" "Zakładka" "Favorito" "Semn de carte" "Закладка" "Záložka" "Zaznamek" "Bokmärke" "ที่คั่นหน้า" "Yer işareti" "Закладка" "Dấu trang" "书签" "書籤"
    ]
    "Brightness higher": [
        "Brightness higher" "إضاءة أعلى" "Més brillantor" "Vyšší jas" "Højere lysstyrke" "Helligkeit höher" "Φωτεινότητα υψηλότερη" "Brillo más alto" "Suurempi kirkkaus" "Luminosité maximale" "בהירות גבוהה יותר" "ब्राइटनेस ज़्यादा" "Povećaj svjetlinu" "Magasabb fényerő" "Kecerahan lebih tinggi" "Aumenta luminosità" "輝度を上げる" "밝기 높게" "Lysstyrke høyere" "Helderheid hoger" "Jasność wyższa" "Brilho mais alto" "Luminozitate mai mare" "Повысить яркость" "Vyšší jas" "Večja svetlost" "Högre ljusstyrka" "สว่างมากขึ้น" "Parlaklık en yüksek" "Яскравість вища" "Độ sáng cao hơn" "调高亮度" "調高亮度"
    ]
    "Calendar": [
        "Calendar" "تقويم" "Calendari" "Kalendář" "Kalender" "Kalender" "Ημερολόγιο" "Calendario" "Kalenteri" "Calendrier" "לוח שנה" "कैलेंडर" "Kalendar" "Naptár" "Kalender" "Calendario" "カレンダー" "캘린더" "Kalender" "Agenda" "Kalendarz" "Calendário" "Calendar" "Календарь" "Kalendár" "Koledar" "Kalender" "ปฏิทิน" "Takvim" "Календар" "Lịch" "日历" "行事曆"
    ]
    "Call": [
        "Call" "اتصال" "Truca" "Hovor" "Ring" "Anruf" "Κλήση" "Llamar" "Soita" "Appel" "להתקשר" "कॉल" "Nazovi" "Hívás" "Panggil" "Chiama" "発信" "통화" "Ring" "Bel" "Połącz" "Ligar" "Apelare" "Позвонить" "Hovor" "Pokliči" "Samtal" "โทร" "Telefon et" "Виклик" "Gọi" "通话" "通話"
    ]
    "Camera": [
        "Camera" "كاميرا" "Càmera" "Fotoaparát" "Kamera" "Kamera" "Κάμερα" "Cámara" "Kamera" "Caméra" "מצלמה" "कैमरा" "Kamera" "Fényképezőgép" "Kamera" "Fotocamera" "カメラ" "카메라" "Kamera" "Camera" "Aparat" "Câmera" "Cameră" "Камера" "Kamera" "Kamera" "Kamera" "กล้อง" "Fotoğraf makinesi" "Камера" "Camera" "相机" "相機"
    ]
    "Card": [
        "Card" "بطاقة" "Targeta" "Karta" "Kort" "Karte" "Κάρτα" "Tarjeta" "Kortti" "Carte" "כרטיס" "कार्ड" "Kartica" "Kártya" "Kartu" "Carta" "カード" "카드" "Kort" "Kaart" "Karta" "Cartão" "Card" "Карта" "Karta" "Kartica" "Kort" "บัตรเครดิต" "Kart" "Картка" "Thẻ" "卡片" "卡片"
    ]
    "Chart column": [
        "Chart column" "مخطط عمودي" "Columna del gràfic" "Sloupec grafu" "Diagramkolonne" "Diagrammspalte" "Γράφημα στηλών" "Diagrama de barras" "Pylväskaavio" "Colonne de graphique" "תרשים עמודות" "चार्ट कॉलम" "Stupac grafikona" "Diagramoszlop" "Bagan kolom" "Colonna grafico" "棒グラフ" "막대 차트" "Søylediagram" "Kolomdiagram" "Wykres słupkowy" "Gráfico de coluna" "Coloană din diagramă" "Гистограмма" "Stĺpec grafu" "Stolpčni grafikon" "Diagramkolumn" "แผนภูมิคอลัมน์" "Sütun grafik" "Стовпчик діаграми" "Biểu đồ cột" "图表柱形图" "長條圖"
    ]
    "Circle": [
        "Circle" "دائرة" "Cercle" "Kruh" "Cirkel" "Kreis" "Κύκλος" "Círculo" "Ympyrä" "Cercle" "עיגול" "वृत्त" "Krug" "Kör" "Lingkaran" "Cerchio" "円" "원" "Sirkel" "Cirkel" "Kółko" "Círculo" "Cerc" "Кружок" "Kruh" "Krog" "Cirkel" "วงกลม" "Daire" "Коло" "Hình tròn" "圆形" "圓形"
    ]
    "Clear text": [
        "Clear text" "مسح النص" "Esborra el text" "Smazat text" "Ryd tekst" "Text löschen" "Διαγραφή κειμένου" "Borrar texto" "Poista teksti" "Effacer le texte" "מחיקת המלל" "टेक्स्ट साफ़ करें" "Očisti tekst" "Szöveg törlése" "Bersihkan teks" "Cancella testo" "テキストを消去" "텍스트 지우기" "Fjern tekst" "Wis tekst" "Wymaż tekst" "Limpar texto" "Ștergeți text" "Очистить текст" "Vymazať text" "Počisti besedilo" "Rensa text" "ล้างข้อความ" "Metni sil" "Прибрати текст" "Xóa văn bản" "清除文本" "清除文字"
    ]
    "Clock": [
        "Clock" "ساعة" "Rellotge" "Hodiny" "Ur" "Uhr" "Ρολόι" "Reloj" "Kello" "Horloge" "שעון" "घड़ी" "Sat" "Óra" "Jam" "Orologio" "時計" "시계" "Klokke" "Klok" "Zegar" "Relógio" "Ceas" "Часы" "Hodiny" "Ura" "Klocka" "นาฬิกา" "Saat" "Годинник" "Đồng hồ" "时钟" "時鐘"
    ]
    "Close": [
        "Close" "إغلاق" "Tanca" "Zavřít" "Luk" "Schließen" "Κλείσιμο" "Cerrar" "Sulje" "Fermer" "סגירה" "बंद करें" "Zatvori" "Bezárás" "Tutup" "Chiudi" "閉じる" "닫기" "Lukk" "Sluit" "Zamknij" "Fechar" "Închidere" "Закрыть" "Zatvoriť" "Zapri" "Stäng" "ปิด" "Kapat" "Закрити" "Đóng" "关闭" "關閉"
    ]
    "Compose": [
        "Compose" "كتابة" "Redacta" "Napsat" "Ny besked" "Erstellen" "Σύνταξη" "Redactar" "Tee uusi" "Composer" "כתיבה" "लिखें" "Sastavi" "Írás" "Tulis" "Scrivi" "新規作成" "작성" "Ny" "Stel op" "Utwórz" "Redigir" "Compunere" "Создать" "Napísať" "Sestavi" "Skapa" "เขียน" "Oluştur" "Створити" "Soạn" "编写" "編寫"
    ]
    "Copy": [
        "Copy" "نسخ" "Còpia" "Zkopírovat" "Kopi" "Kopieren" "Αντιγραφή" "Copia" "Kopioi" "Copier" "העתקה" "कॉपी" "Kopija" "Másolás" "Salin" "Copia" "コピー" "복사" "Kopiér" "Kopieer" "Kopiuj" "Copiar" "Copiere" "Копия" "Kopírovať" "Kopiraj" "Kopia" "คัดลอก" "Kopyala" "Скопіювати" "Sao chép" "拷贝" "拷貝"
    ]
    "Counterclockwise curved arrow": [
        "Counterclockwise curved arrow" "سهم منحنٍ عكس اتجاه عقارب الساعة" "Fletxa corbada en sentit antihorari" "Zahnutá šipka proti směru hodinových ručiček" "Buet pil, der peger mod uret" "Gebogener Pfeil gegen den Uhrzeigersinn" "Αριστερόστροφο καμπυλωτό βέλος" "Flecha curvada en sentido antihorario" "Vastapäivään kaartuva nuoli" "Flèche incurvée dans le sens inverse des aiguilles d’une montre" "חץ מעוקל נגד כיוון השעון" "घड़ी की विपरीत दिशा में घुमावदार ऐरो" "Zakrivljena strelica ulijevo" "Az óramutató járásával ellentétes irányba görbülő nyíl" "Panah melengkung berlawanan arah jarum jam" "Freccia curva in senso antiorario" "反時計回りに曲がった矢印" "반시계 방향의 곡선 화살표" "Buet pil som peker mot klokken" "Linksom gebogen pijl" "Zakrzywiona strzałka skierowana przeciwnie do ruchu wskazówek zegara" "Seta curva no sentido anti-horário" "Săgeată curbată în sens antiorar" "Стрелка, закругляющаяся против часовой стрелки" "Šípka proti smeru hodinových ručičiek" "Ukrivljena puščica v nasprotni smeri urnega kazalca" "Böjd pil moturs" "ลูกศรโค้งทวนเข็มนาฬิกา" "Saat yönünün tersinde kıvrık ok" "Вигнута стрілка, повернута проти годинникової стрілки" "Mũi tên cong xoay ngược chiều kim đồng hồ" "逆时针弯曲箭头" "逆時針彎曲箭頭"
    ]
    "Day": [
        "Day" "يوم" "Dia" "Den" "Dag" "Tag" "Ημέρα" "Día" "Päivä" "Jour" "יום" "दिन" "Dan" "Nap" "Hari" "Giorno" "日" "일" "Dag" "Dag" "Dzień" "Dia" "Zi" "День" "Deň" "Dan" "Dag" "วัน" "Gün" "День" "Ngày" "天" "天"
    ]
    "Decrement": [
        "Decrement" "إنقاص" "Redueix" "Snížení" "Sænk" "Verringern" "Μείωση" "Disminución" "Vähennä" "Décrémenter" "הפחתה" "कमी" "Smanjenje" "Csökkentés" "Pengurangan" "Diminuisci" "減らす" "감소" "Reduser" "Verlaag" "Zmniejszenie" "Diminuir" "Decrement" "Уменьшить" "Zníženie" "Zmanjšaj" "Minskning" "ลดลง" "Azalt" "Зменшити значення" "Mức giảm" "减量" "減量"
    ]
    "Dismiss popup": [
        "Dismiss popup" "استبعاد القائمة المنبثقة" "Tanca la finestra emergent" "Zavřít vyskakovací okno" "Luk lokalmenu" "Einblendmenü schließen" "Απόρριψη αναδυόμενου παράθυρου" "Cerrar mensaje" "Sulje ponnahdusikkuna" "Fermer le pop-up" "סגירת החלון הקופצני" "पॉप-अप ख़ारिज करें" "Zatvori skočni" "Felugró eltüntetése" "Tutup popup" "Chiudi finestra a comparsa" "ポップアップを閉じる" "팝업 닫기" "Lukk lokalmeny" "Sluit melding" "Zamknij okno wyskakujące" "Fechar popup" "Ignorați pop-up" "Закрыть всплывающее меню" "Zrušiť vyskakovacie okno" "Opusti pojavno okno" "Avfärda popup" "ปิดทิ้งหน้าต่างที่แสดงขึ้น" "Açılır pencereyi kapat" "Прибрати спливний елемент" "Bỏ qua phần bật lên" "关闭弹出式窗口" "關閉彈出式視窗"
    ]
    "Do not disturb": [
        "Do not disturb" "عدم الإزعاج" "No molestar" "Nerušit" "Forstyr ikke" "Nicht stören" "Μην ενοχλείτε" "No molestar" "Älä häiritse" "Ne pas déranger" "נא לא להפריע" "डू नॉट डिस्टर्ब" "Zabrana ometanja" "Ne zavarjanak" "Jangan ganggu" "Non disturbare" "おやすみモード" "방해금지 모드" "Ikke forstyrr" "Niet storen" "Nie przeszkadzać" "Não perturbe" "Nu deranjați" "Не беспокоить" "Nerušiť" "Ne moti" "Stör ej" "ห้ามรบกวน" "Rahatsız etme" "Не турбувати" "Không làm phiền" "勿扰模式" "勿擾模式"
    ]
    "Document": [
        "Document" "مستند" "Document" "Dokument" "Dokument" "Dokument" "Έγγραφο" "Documento" "Dokumentti" "Document" "מסמך" "दस्तावेज़" "Dokument" "Dokumentum" "Dokumen" "Documento" "書類" "문서" "Dokument" "Document" "Dokument" "Documento" "Document" "Документ" "Dokument" "Dokument" "Dokument" "เอกสาร" "Belge" "Документ" "Tài liệu" "文稿" "文件"
    ]
    "Double tap to collapse the sheet.": [
        "Double tap to collapse the sheet." "اضغط مرتين لطي الورقة." "Fes dos tocs per contreure el full." "Poklepáním list sbalíte." "Dobbelttryk for at skjule arket." "Doppeltippe, um das Blatt zu reduzieren." "Αγγίξτε δύο φορές για σύμπτυξη του φύλλου." "Toca dos veces para contraer la hoja." "Pienennä sivu kaksoisnapauttamalla." "Touchez deux fois pour condenser la feuille." "יש להקיש פעמיים כדי לכווץ את הגיליון." "शीट को संक्षिप्त करने के लिए डबल टैप करें।" "Dodirnite dvaput za sažimanje lista." "Koppintson duplán a lap összecsukásához." "Ketuk dua kali untuk menciutkan lembar." "Tocca due volte per contrarre il pannello." "シートを折りたたむには、ダブルタップします。" "시트를 접으려면 두 번 탭하십시오." "Dobbelttrykk for å minimere arket." "Tik dubbel om het werkblad samen te vouwen." "Stuknij dwukrotnie, aby zwinąć arkusz." "Toque duas vezes para contrair a folha." "Apăsați dublu pentru a restrânge foaia." "Коснитесь дважды, чтобы свернуть лист." "Dvojitým klepnutím zbalíte hárok." "Dvotapnite, da strnete list." "Tryck snabbt två gånger för att förminska bladet." "แตะสองครั้งเพื่อยุบแผ่นงาน" "Sayfa içeriğini gizlemek için çift dokunun." "Торкніть двічі, щоб згорнути аркуш." "Chạm hai lần để thu gọn bảng." "轻点两下折叠表单。" "點兩下來收合表單。"
    ]
    "Double tap to expand the sheet.": [
        "Double tap to expand the sheet." "اضغط مرتين لتوسيع الورقة." "Fes dos tocs per expandir el full." "Poklepáním list rozbalíte." "Dobbelttryk for at udvide arket." "Doppeltippe, um das Blatt zu erweitern." "Αγγίξτε δύο φορές για ανάπτυξη του φύλλου." "Toca dos veces para expandir la hoja." "Laajenna sivu kaksoisnapauttamalla." "Touchez deux fois pour agrandir la feuille." "יש להקיש פעמיים כדי להרחיב את הגיליון." "शीट को विस्तारित करने के लिए डबल टैप करें।" "Dodirnite dvaput za proširenje lista." "Koppintson duplán a lap kibontásához." "Ketuk dua kali untuk memperluas lembar." "Tocca due volte per espandere il pannello." "シートを拡げるには、ダブルタップします。" "시트를 확장하려면 두 번 탭하십시오." "Dobbelttrykk for å utvide arket." "Tik dubbel om het werkblad uit te vouwen." "Stuknij dwukrotnie, aby rozwinąć arkusz." "Toque duas vezes para expandir a folha." "Apăsați dublu pentru a extinde foaia." "Коснитесь дважды, чтобы развернуть лист." "Dvojitým klepnutím rozbalíte hárok." "Dvotapnite za razširitev lista." "Tryck snabbt två gånger för att utvidga bladet." "แตะสองครั้งเพื่อขยายแผ่นงาน" "Sayfayı genişletmek için çift dokunun." "Торкніть двічі, щоб розгорнути аркуш." "Chạm hai lần để mở rộng bảng." "轻点两下展开表单。" "點兩下來展開表單。"
    ]
    "Double-tap to change month and year": [
        "Double-tap to change month and year" "اضغط مرتين لتغيير الشهر والسنة" "Fes dos tocs per canviar el mes i l’any" "Chcete‑li změnit měsíc a\u{a0}rok, poklepejte" "Dobbelttryk for at ændre måned og år" "Zum Ändern von Monat und Jahr doppeltippen" "Αγγίξτε δύο φορές για αλλαγή του μήνα και του έτους" "Toca dos veces para cambiar el mes y el año" "Muuta kuukautta ja vuotta kaksoisnapauttamalla" "Touchez deux fois pour modifier le mois et l’année." "יש להקיש פעמיים לשינוי החודש והשנה" "महीना और वर्ष बदलने के लिए डबल टैप करें" "Dodirnite dvaput za promjenu mjeseca i godine" "Koppintson duplán a hónap és az év módosításához" "Ketuk dua kali untuk mengubah bulan dan tahun" "Tocca due volte per modificare mese e anno" "月と年を変更するには、ダブルタップします" "월 및 연도를 변경하려면 두 번 탭하십시오." "Dobbelttrykk for å endre måned eller år" "Tik dubbel om de maand en het jaar te wijzigen" "Stuknij dwukrotnie, aby zmienić miesiąc i\u{a0}rok" "Toque duas vezes para alterar o mês e o ano" "Apăsați dublu pentru a schimba luna și anul" "Коснитесь дважды, чтобы изменить месяц и\u{a0}год" "Dvojitým klepnutím zmeníte mesiac a\u{a0}rok" "Dvotapnite za spremembo meseca in leta" "Tryck snabbt två gånger om du vill ändra månad och år" "แตะสองครั้งเพื่อเปลี่ยนเดือนและปี" "Ayı ve yılı değiştirmek için çift dokunun" "Торкніть двічі, щоб змінити місяць і рік" "Chạm hai lần để thay đổi tháng và năm" "轻点两下更改月份和年份" "點兩下來更改月份和年份"
    ]
    "Down": [
        "Down" "أسفل" "Avall" "Dolů" "Ned" "Nach unten" "Κάτω" "Abajo" "Alas" "Vers le bas" "למטה" "नीचे" "Dolje" "Le" "Bawah" "Giù" "下" "아래쪽" "Ned" "Omlaag" "W dół" "Para Baixo" "Jos" "Вниз" "Nadol" "Dol" "Nedåt" "ลูกศรชี้ลง" "Aşağı" "Униз" "Xuống" "向下" "向下"
    ]
    "Download": [
        "Download" "تنزيل" "Descarrega" "Stáhnout" "Hent" "Download" "Λήψη" "Descargar" "Lataa" "Télécharger" "הורדה" "डाउनलोड करें" "Preuzmi" "Letöltés" "Unduh" "Download" "ダウンロード" "다운로드" "Last ned" "Download" "Pobierz" "Baixar" "Descărcare" "Загрузить" "Stiahnuť" "Prenesi" "Hämta" "ดาวน์โหลด" "Indir" "Викачати" "Tải về" "下载" "下載"
    ]
    "Drag": [
        "Drag" "سحب" "Arrossega" "Přetáhnout" "Træk" "Bewegen" "Μεταφορά" "Arrastrar" "Vedä" "Faire glisser" "גרירה" "ड्रैग करें" "Povlačenje" "Húzás" "Seret" "Trascina" "ドラッグ" "드래그" "Dra" "Sleep" "Przeciągaj" "Arrastar" "Tragere" "Перетянуть" "Potiahnuť" "Povleci" "Dra" "ลาก" "Sürükle" "Тягнути" "Kéo" "拖移" "拖移"
    ]
    "Edit": [
        "Edit" "تعديل" "Edita" "Upravit" "Rediger" "Bearbeiten" "Επεξεργασία" "Editar" "Muokkaa" "Modifier" "עריכה" "संपादित करें" "Uredi" "Szerkesztés" "Edit" "Modifica" "編集" "편집" "Rediger" "Bewerk" "Edycja" "Editar" "Editare" "Изменить" "Upraviť" "Uredi" "Redigera" "แก้ไข" "Düzenle" "Редагувати" "Sửa" "编辑" "編輯"
    ]
    "Error": [
        "Error" "خطأ" "Error" "Chyba" "Fejl" "Fehler" "Σφάλμα" "Error" "Virhe" "Erreur" "שגיאה" "एरर" "Greška" "Hiba" "Kesalahan" "Errore" "エラー" "오류" "Feil" "Fout" "Błąd" "Erro" "Eroare" "Ошибка" "Chyba" "Napaka" "Fel" "ข้อผิดพลาด" "Hata" "Помилка" "Lỗi" "错误" "錯誤"
    ]
    "Expanded": [
        "Expanded" "موسع" "Expandit" "Rozbaleno" "Vist" "Erweitert" "Αναπτύχθηκε" "Expandida" "Laajennettu" "Étendue" "מורחב" "विस्तारित" "Prošireno" "Kibontva" "Diperluas" "Espanso" "拡げられました" "확장됨" "Utvidet" "Uitgevouwen" "Rozwinięty" "Expandido" "Extins" "Развернуто" "Rozbalené" "Razširjeno" "Utvidgad" "ขยายแล้ว" "İçerik gösteriliyor" "Розгорнуто" "Được mở rộng" "已展开" "已展開"
    ]
    "Favorite": [
        "Favorite" "المفضلة" "Favorit" "Oblíbené" "Favorit" "Favorit" "Αγαπημένο" "Favorito" "Suosikki" "Favori" "מועדף" "पसंदीदा" "Omiljeno" "Kedvenc" "Favorit" "Preferito" "お気に入り" "즐겨찾기" "Favoritt" "Favoriet" "Dodaj do ulubionych" "Favorito" "Favorită" "Избранное" "Pridať medzi obľúbené" "Priljubljeno" "Favorit" "รายการโปรด" "Favori" "Улюблені" "Ưa thích" "个人收藏" "喜好項目"
    ]
    "Flash": [
        "Flash" "فلاش" "Flaix" "Blesk" "Blitz" "Blitz" "Φλας" "Flash" "Salama" "Flash" "פלאש" "फ़्लैश" "Bljeskalica" "Vaku" "Kilat" "Flash" "フラッシュ" "플래시" "Blits" "Flitser" "Lampa błyskowa" "Flash" "Bliț" "Вспышка" "Blesk" "Bliskavica" "Blixt" "แฟลช" "Flaş" "Спалах" "Đèn flash" "闪光灯" "閃光燈"
    ]
    "Forward": [
        "Forward" "الأمام" "Endavant" "Vpřed" "Frem" "Weiter" "Εμπρός" "Adelante" "Eteenpäin" "Suivant" "קדימה" "फ़ॉरवर्ड करें" "Naprijed" "Előre" "Maju" "Avanti" "進む" "앞으로" "Fram" "Volgende" "Dalej" "Avançar" "Înainte" "Вперед" "Dopredu" "Naprej" "Framåt" "ไปข้างหน้า" "İleri" "Далі" "Chuyển tiếp" "前进" "往前"
    ]
    "Gear shape": [
        "Gear shape" "شكل ترس" "Forma d’engranatge" "Tvar ozubeného kola" "Tandhjulsfigur" "Zahnradform" "Σχήμα γραναζιού" "Figura de engranaje" "Hammasrataskuvio" "Forme de roue dentée" "צורת גלגל שיניים" "गियर आकार" "Oblik zupčanika" "Fogaskerékalakzat" "Bentuk gerigi" "Forma di ingranaggio" "歯車の図形" "톱니바퀴 모양" "Tannhjulfigur" "Tandwielvorm" "Kształt koła zębatego" "Forma de engrenagem" "Formă de roată zimțată" "Фигура шестеренки" "Tvar ozubeného kolesa" "Oblika zobnika" "Kugghjulsform" "รูปเฟือง" "Dişli şekli" "Форма шестірні" "Hình bánh răng" "齿轮形状" "齒輪形狀"
    ]
    "Gear shape, filled": [
        "Gear shape, filled" "شكل ترس، ممتلئ" "Forma d’engranatge, icona plena" "Tvar ozubeného kola, vyplněný" "Tandhjulsfigur, udfyldt" "Zahnradform, gefüllt" "Σχήμα γραναζιού, γεμισμένο" "Figura de engranaje, con relleno" "Hammasrataskuvio, täytetty" "Forme de roue dentée, icône pleine" "צורת גלגל שיניים, מלאה" "गियर आकृति, भरी हुई" "Oblik zupčanika, ispunjen" "Fogaskerék alakzat, kitöltött" "Bentuk roda gigi, padat" "Forma di ingranaggio, piena" "歯車の図形（塗りつぶし）" "채워진 톱니바퀴 모양" "Tannhjulfigur, fylt" "Tandwielvorm, gevuld" "Kształt koła zębatego, wypełniony" "Formato de engrenagem, preenchido" "Formă de roată dințată, plină" "Форма шестеренки, с заливкой" "Tvar ozubeného kolesa, vyplnený" "Oblika zobnika, zapolnjena" "Kugghjulsform, fylld" "รูปเฟือง, แบบทึบ" "Dişli şekli, içi dolu" "Форма шестірні, із заповненням" "Hình bánh răng, được tô kín" "齿轮形状，实心" "齒輪形狀，填滿"
    ]
    "Get mail": [
        "Get mail" "إحضار البريد" "Rep el correu" "Přijmout poštu" "Hent post" "E-Mail empfangen" "Λήψη email" "Recibir correo" "Hae viestit" "Relever" "טעינת דואר" "मेल प्राप्त करें" "Učitaj poštu" "Levelek letöltése" "Dapatkan mail" "Ricevi mail" "受信" "메일 가져오기" "Hent post" "Haal op" "Pobierz pocztę" "Receber" "Preia e-mailurile" "Получить почту" "Stiahnuť emaily" "Pridobi pošto" "Hämta e-post" "รับเมล" "Postayı al" "Отримати пошту" "Nhận thư" "收取邮件" "收取郵件"
    ]
    "Gift": [
        "Gift" "هدية" "Regal" "Dárek" "Gave" "Geschenk" "Δώρο" "Regalo" "Lahja" "Cadeau" "מתנה" "उपहार" "Dar" "Ajándék" "Kado" "Regalo" "ギフト" "선물" "Gave" "Cadeau" "Podaruj" "Presente" "Cadou" "Подарок" "Darček" "Darilo" "Present" "ของขวัญ" "Hediye" "Подарунок" "Quà tặng" "礼物" "禮物"
    ]
    "Go down": [
        "Go down" "الانتقال لأسفل" "Ves avall" "Dolů" "Gå ned" "Runter" "Μετάβαση κάτω" "Bajar" "Siirry alas" "Descendre" "למטה" "नीचे जाएँ" "Prijelaz dolje" "Ugrás lefelé" "Ke bawah" "Vai giù" "下に移動" "아래로 이동" "Gå ned" "Omlaag" "Na dół" "Ir para baixo" "Deplasare în jos" "Перейти вниз" "Prejsť nadol" "Pojdi dol" "Gå nedåt" "ลง" "Aşağı git" "Униз" "Đi xuống" "向下移动" "往下"
    ]
    "Go up": [
        "Go up" "الانتقال لأعلى" "Ves amunt" "Nahoru" "Gå op" "Hoch" "Μετάβαση πάνω" "Subir" "Siirry ylös" "Monter" "למעלה" "ऊपर जाएँ" "Prijelaz gore" "Ugrás felfelé" "Ke atas" "Vai su" "上に移動" "위로 이동" "Gå opp" "Omhoog" "Do góry" "Ir para cima" "Deplasare în sus" "Перейти вверх" "Prejsť nahor" "Pojdi gor" "Gå uppåt" "ขึ้น" "Yukarı git" "Угору" "Đi lên" "向上移动" "往上"
    ]
    "Grid 2x2": [
        "Grid 2x2" "مربعات ٢×٢" "Retícula 2x2" "Mřížka 2x2" "Net 2x2" "Gitter 2x2" "Πλέγμα 2x2" "Cuadrícula 2 por 2" "Ruudukko 2 kertaa 2" "Grille 2x2" "רשת 2x2" "ग्रिड 2x2" "Rešetka 2x2" "2x2-es rács" "Grid 2x2" "Griglia 2x2" "グリッド2x2" "격자 2x2" "Rutenett 2x2" "Raster 2x2" "Siatka 2x2" "Grade 2 por 2" "Grilă 2x2" "Сетка 2\u{a0}×\u{a0}2" "Mriežka 2x2" "Mreža 2 x 2" "Rutnät 2 x 2" "เส้นตาราง 2x2" "Izgara 2x2" "Сітка 2x2" "Lưới 2x2" "网格2x2" "格狀2x2"
    ]
    "Grid view": [
        "Grid view" "عرض كشبكة" "Vista de retícula" "Mřížka" "Netoversigt" "Rasterdarstellung" "Προβολή πλέγματος" "Visualización como cuadrícula" "Ruudukkonäkymä" "Présentation en grille" "תצוגת רשת" "ग्रिड दृश्य" "Prikaz rešetke" "Rácsnézet" "Tampilan grid" "Vista griglia" "グリッド表示" "격자 보기" "Rutenettvisning" "Rasterweergave" "Widok siatki" "Visualização por grade" "Vizualizare grilă" "Вид сеткой" "Zobrazenia Mriežka" "Pogled mreže" "Rutnätsvy" "มุมมองตาราง" "Izgara görüntüsü" "Сітка" "Chế độ xem lưới" "网格视图" "格狀顯示方式"
    ]
    "Half screen": [
        "Half screen" "نصف الشاشة" "Mitja pantalla" "Půl obrazovky" "Halv skærm" "Halber Bildschirm" "Μισή οθόνη" "Media pantalla" "Puolikas näyttö" "Fiche sur la moitié de l’écran" "חצי מסך" "आधी स्‍क्रीन" "Pola zaslona" "Fél képernyő" "Layar setengah" "A schermo dimezzato" "ハーフスクリーン" "절반 화면" "Halv skjerm" "Half scherm" "Połowa ekranu" "Metade da tela" "Jumătate de ecran" "На пол-экрана" "Polovičná obrazovka" "Polovica zaslona" "Halv skärm" "ครึ่งหน้าจอ" "Yarım ekran" "Половина екрана" "Nửa màn hình" "半屏" "一半螢幕"
    ]
    "Hide": [
        "Hide" "إخفاء" "Oculta" "Skrýt" "Skjul" "Ausblenden" "Απόκρυψη" "Ocultar" "Kätke" "Masquer" "הסתרה" "छिपाएँ" "Sakrij" "Elrejtés" "Sembunyikan" "Nascondi" "非表示" "가리기" "Skjul" "Verberg" "Ukryj" "Ocultar" "Ascundere" "Скрыть" "Skryť" "Skrij" "Göm" "ซ่อน" "Gizle" "Сховати" "Ẩn" "隐藏" "隱藏"
    ]
    "Home": [
        "Home" "منزل" "Inici" "Dům" "Hjem" "Zuhause" "Αφετηρία" "Casa" "Koti" "Accueil" "בית" "घर" "Dom" "Otthon" "Utama" "Casa" "ホーム" "집" "Hjem" "Huis" "Dom" "Casa" "Acasă" "Дом" "Dom" "Dom" "Hem" "ที่อยู่เริ่มต้น" "Ev" "Home" "Nhà" "主页" "住家"
    ]
    "Hour": [
        "Hour" "ساعة" "Hora" "Hodina" "Time" "Stunde" "Ώρα" "Hora" "Tunti" "Heure" "שעה" "घंटा" "Sat" "Óra" "Jam" "Ora" "時間" "시간" "Time" "Uur" "Godzina" "Hora" "Oră" "Час" "Hodina" "Ura" "Timme" "ชั่วโมง" "Saat" "Година" "Giờ" "小时" "小時"
    ]
    "In progress": [
        "In progress" "قيد التقدم" "En curs" "Probíhá" "I gang" "In Arbeit" "Σε εξέλιξη" "En curso" "Meneillään" "En cours" "מתבצע" "जारी" "U tijeku" "Folyamatban" "Dalam proses" "In corso" "進行中" "진행 중" "Pågår" "Bezig" "W toku" "Em andamento" "În curs" "Идет выполнение операции" "Prebieha" "V teku" "Pågår" "ทำงานอยู่" "Sürüyor" "Виконується" "Đang tiến hành" "进行中" "進行中"
    ]
    "Increment": [
        "Increment" "زيادة" "Augmenta" "Zvýšení" "Hæv" "Erhöhen" "Αύξηση" "Aumento" "Lisää" "Incrémenter" "הגדלה" "वृद्धि" "Povećanje" "Növelés" "Penambahan" "Aumenta" "増やす" "증가" "Øk" "Verhoog" "Zwiększenie" "Aumentar" "Incrementați" "Увеличить" "Zvýšenie" "Povečaj" "Ökning" "เพิ่มขึ้น" "Artır" "Збільшити значення" "Mức tăng" "增量" "增量"
    ]
    "Info": [
        "Info" "معلومات" "Informació" "Informace" "Info" "Informationen" "Πληροφορίες" "Información" "Tiedot" "Informations" "פרטים" "जानकारी" "Informacije" "Infó" "Info" "Info" "情報" "정보" "Info" "Info" "Informacje" "Informações" "Informații" "Информация" "Informácie" "Informacije" "Info" "ข้อมูล" "Bilgi" "Інформація" "Thông tin" "简介" "資訊"
    ]
    "Left": [
        "Left" "اليسار" "Esquerra" "Doleva" "Venstre" "Links" "Αριστερά" "Izquierda" "Vasemmalle" "Gauche" "שמאל" "बायाँ" "Lijevo" "Bal" "Kiri" "Sinistra" "左" "왼쪽" "Venstre" "Links" "W lewo" "Esquerda" "Stânga" "Влево" "Doľava" "Levo" "Vänster" "ลูกศรชี้ซ้าย" "Sol" "Ліворуч" "Bên trái" "向左" "向左"
    ]
    "Link": [
        "Link" "رابط" "Enllaç" "Odkaz" "Link" "Link" "Σύνδεσμος" "Enlace" "Linkki" "Lien" "קישור" "लिंक" "Link" "Link" "Tautan" "Link" "リンク" "링크" "Lenke" "Link" "Łącze" "Link" "Link" "Ссылка" "Odkaz" "Povezava" "Länk" "ลิงก์" "Bağlantı" "Посилання" "Liên kết" "链接" "連結"
    ]
    "List": [
        "List" "قائمة" "Llista" "Seznam" "Liste" "Liste" "Λίστα" "Lista" "Luettelo" "Liste" "רשימה" "सूची" "Popis" "Lista" "Daftar" "Elenco" "リスト" "목록" "Liste" "Lijst" "Lista" "Lista" "Listă" "Список" "Zoznam" "Seznam" "Lista" "ลิสต์" "Liste" "Список" "Danh sách" "列表" "列表"
    ]
    "Location services": [
        "Location services" "خدمات الموقع" "Localització" "Polohové služby" "Lokalitetstjenester" "Ortungsdienste" "Υπηρεσίες τοποθεσίας" "Localización" "Sijaintipalvelut" "Service de localisation" "שירותי מיקום" "स्थान सेवा" "Lokacijske usluge" "Helymeghatározás" "Layanan lokasi" "Localizzazione" "位置情報サービス" "위치 서비스" "Stedstjenester" "Locatievoorzieningen" "Usługi lokalizacji" "Serviços de localização" "Servicii de localizare" "Службы геолокации" "Lokalizačné služby" "Lokacijske storitve" "Platstjänster" "บริการหาตำแหน่งที่ตั้ง" "Konum servisleri" "Служби локації" "Dịch vụ định vị" "定位服务" "定位服務"
    ]
    "Lock": [
        "Lock" "قفل" "Bloqueja" "Zamknout" "Lås" "Schloss" "Κλείδωμα" "Bloqueo" "Lukko" "Verrouiller" "נעילה" "लॉक" "Zaključaj" "Lakat" "Kunci" "Blocca" "ロック" "잠금" "Lås" "Vergrendel" "Blokada" "Bloquear" "Blocare" "Замок" "Zamknúť" "Zakleni" "Lås" "ล็อค" "Kilitle" "Замкнути" "Khóa" "锁定" "鎖頭"
    ]
    "Love": [
        "Love" "أحببته" "M’agrada" "Super" "Kærlighed" "Liebe" "Μου αρέσει πολύ" "Me gusta" "Pidän" "Amour" "סימון ״אהבתי״" "बहुत पसंद" "Ljubav" "Szeretem" "Cinta" "Mi piace" "ラブ" "좋아요" "Hjerte" "Hartje" "Kocham" "Gostei" "Apreciere" "Очень нравится" "Páči sa mi" "Pri srcu mi je" "Kärlek" "ชอบ" "Kırmızı kalp ekle" "Люблю" "Yêu thích" "喜欢" "喜愛"
    ]
    "Message": [
        "Message" "رسالة" "Missatge" "Zpráva" "Besked" "Nachricht" "Μήνυμα" "Mensaje" "Viesti" "Message" "הודעה" "संदेश" "Poruka" "Üzenet" "Pesan" "Messaggio" "メッセージ" "메시지" "Melding" "Bericht" "Wiadomość" "Mensagem" "Mesaj" "Сообщение" "Správa" "Sporočilo" "Meddelande" "ข้อความ" "Mesaj" "Повідомлення" "Tin nhắn" "信息" "訊息"
    ]
    "Microphone": [
        "Microphone" "ميكروفون" "Micròfon" "Mikrofon" "Mikrofon" "Mikrofon" "Μικρόφωνο" "Micrófono" "Mikrofoni" "Micro" "מיקרופון" "माइक्रोफ़ोन" "Mikrofon" "Mikrofon" "Mikrofon" "Microfono" "マイク" "마이크" "Mikrofon" "Microfoon" "Mikrofon" "Microfone" "Microfon" "Микрофон" "Mikrofón" "Mikrofon" "Mikrofon" "ไมโครโฟน" "Mikrofon" "Мікрофон" "Micrô" "麦克风" "麥克風"
    ]
    "Minute": [
        "Minute" "دقيقة" "Minut" "Minuta" "Minut" "Minute" "Λεπτό" "Minuto" "Minuutti" "Minute" "‏דקה" "मिनट" "Minuta" "Perc" "Menit" "Minuto" "分" "분" "Minutt" "Minuut" "Minuta" "Minuto" "Minut" "Минута" "Minúta" "Minuta" "Minut" "นาที" "Dakika" "Хвилина" "Phút" "分钟" "分鐘"
    ]
    "Month": [
        "Month" "شهر" "Mes" "Měsíc" "Måned" "Monat" "Μήνας" "Mes" "Kuukausi" "Mois" "חודש" "महीने" "Mjesec" "Hónap" "Bulan" "Mese" "か月" "월" "Måned" "Maand" "Miesiąc" "Mês" "Lună" "Месяц" "Mesiac" "Mesec" "Månad" "เดือน" "Ay" "Місяць" "Tháng" "月" "月"
    ]
    "More": [
        "More" "المزيد" "Més" "Více" "Mere" "Weitere" "Περισσότερα" "Más" "Enemmän" "Plus" "עוד" "अधिक" "Više" "Továbbiak" "Lainnya" "Altro" "さらに表示" "더 보기" "Mer" "Meer" "Więcej" "Mais" "Mai multe" "Еще" "Viac" "Več" "Mer" "เพิ่มเติม" "Daha Fazla" "Ще" "Thêm" "更多" "更多"
    ]
    "Mostly cloudy": [
        "Mostly cloudy" "غائم أغلب الوقت" "Força núvols" "Převážně zataženo" "Mest skyet" "Meist bewölkt" "Συννεφιά κυρίως" "Mayormente nublado" "Lähinnä pilvistä" "Ciel couvert" "מעונן לרוב" "ज़्यादातर बादल" "Većinom oblačno" "Többnyire felhős idő" "Berawan tebal" "Prevalentemente nuvoloso" "曇り時々晴れ" "대체로 흐림" "Stort sett overskyet" "Halfbewolkt" "Głównie chmury" "Nublado" "Predominant înnorat" "Преимущественно облачно" "Prevažne zamračené" "Pretežno oblačno" "Mest molnigt" "เมฆเป็นส่วนมาก" "Çok bulutlu" "Переважно хмарно" "Trời nhiều mây" "大部多云" "多雲時陰"
    ]
    "Move": [
        "Move" "نقل" "Trasllada" "Přesunout" "Flyt" "Bewegen" "Μετακίνηση" "Trasladar" "Siirrä" "Déplacer" "העברה" "मूव करें" "Premjesti" "Áthelyezés" "Pindahkan" "Sposta" "移動" "이동" "Flytt" "Verplaats" "Przenieś" "Mover" "Mutare" "Переместить" "Presunúť" "Premakni" "Flytta" "ย้าย" "Taşı" "Перемістити" "Di chuyển" "移动" "搬移"
    ]
    "Move down": [
        "Move down" "تحريك لأسفل" "Mou cap avall" "Posunout dolů" "Flyt ned" "Nach unten bewegen" "Μετακίνηση κάτω" "Bajar" "Siirry alaspäin" "Déplacer vers le bas" "הזזה למטה" "नीचे मूव करें" "Pomakni prema dolje" "Mozgatás lefelé" "Pindahkan ke bawah" "Sposta verso il basso" "下に移動" "아래로 이동" "Flytt nedover" "Omlaag" "Przenieś w\u{a0}dół" "Mover para baixo" "Deplasați în jos" "Переместить вниз" "Posunúť nadol" "Premakni navzdol" "Flytta nedåt" "เลื่อนลง" "Aşağı taşı" "Змістити вниз" "Di chuyển xuống" "向下移动" "向下移動"
    ]
    "Move up": [
        "Move up" "تحريك لأعلى" "Mou cap amunt" "Posunout nahoru" "Flyt op" "Nach oben bewegen" "Μετακίνηση πάνω" "Subir" "Siirry ylöspäin" "Déplacer vers le haut" "הזזה למעלה" "ऊपर मूव करें" "Pomakni prema gore" "Mozgatás felfelé" "Pindahkan ke atas" "Sposta verso l’alto" "上に移動" "위로 이동" "Flytt oppover" "Omhoog" "Przenieś do góry" "Mover para cima" "Deplasați în sus" "Переместить вверх" "Posunúť nahor" "Premakni navzgor" "Flytta uppåt" "เลื่อนขึ้น" "Yukarı taşı" "Змістити вгору" "Di chuyển lên" "向上移动" "向上移動"
    ]
    "Notifications": [
        "Notifications" "الإشعارات" "Notificacions" "Oznámení" "Notifikationer" "Mitteilungen" "Γνωστοποιήσεις" "Notificaciones" "Ilmoituksia" "Notifications" "עדכונים" "सूचनाएँ" "Obavijesti" "Értesítések" "Notifikasi" "Notifiche" "通知" "알림" "Varslinger" "Meldingen" "Powiadomienia" "Notificações" "Notificări" "Уведомления" "Hlásenia" "Obvestila" "Notiser" "การแจ้งเตือน" "Bildirimler" "Сповіщення" "Thông báo" "通知" "通知"
    ]
    "Page {0} of {1}": [
        "Page {0} of {1}" "صفحة {0} من {1}" "Pàgina {0} de {1}" "Stránka {0} z\u{a0}{1}" "Side {0} af {1}" "Seite {0} von {1}" "Σελίδα {0} από {1}" "Página {0} de {1}" "Sivu {0} kautta {1}" "Page {0} sur {1}" "עמוד {0} מתוך {1}" "{1} पृष्ठों में से पृष्ठ {0}" "Stranica {0} od {1}" "{0}/{1}. oldal" "Halaman {0} dari {1}" "Pagina {0} di {1}" "全{1}ページ中{0}ページ目" "총 {1}페이지 중에서 {0}페이지" "Side {0} av {1}" "Pagina {0} van {1}" "Strona {0} z {1}" "Página {0} de {1}" "Pagina {0} din {1}" "Страница {0} из {1}" "Strana {0} z\u{a0}{1}" "Stran {0} od {1}" "Sida {0} av {1}" "หน้าที่ {0} จาก {1}" "Sayfa {0} / {1}" "Сторінка {0} із {1}" "Trang {0} trên {1}" "第{0}页（共{1}页）" "第{0}頁（共{1}頁）"
    ]
    "Pause": [
        "Pause" "إيقاف مؤقت" "Pausa" "Pozastavit" "Pause" "Pause" "Παύση" "Pausa" "Keskeytä" "Pause" "השהיה" "पॉज़ करें" "Pauza" "Szüneteltetés" "Jeda" "Pausa" "一時停止" "일시 정지" "Pause" "Pauzeer" "Pauza" "Pausar" "Suspendare" "Пауза" "Pozastaviť" "Začasno ustavi" "Pausa" "หยุดพัก" "Duraklat" "Призупинити" "Tạm dừng" "暂停" "暫停"
    ]
    "Person silhouette": [
        "Person silhouette" "صورة ظلية لشخص" "Silueta de persona" "Silueta osoby" "Silhuet af person" "Silhouette einer Person" "Σιλουέτα ατόμου" "Silueta de una persona" "Henkilön siluetti" "Silhouette de personne" "צללית של אדם" "व्यक्ति का सिल्हूट" "Silueta osobe" "Személy sziluettje" "Siluet orang" "Sagoma di una persona" "人のシルエット" "사람 실루엣" "Personsilhuett" "Silhouet van een persoon" "Sylwetka osoby" "Silhueta de pessoa" "Siluetă de persoană" "Силуэт человека" "Silueta osoby" "Silhueta osebe" "Personsilhuett" "ภาพเงาคน" "Kişi silüeti" "Силует людини" "Hình bóng người" "人物剪影" "人像剪影"
    ]
    "Person silhouette, filled": [
        "Person silhouette, filled" "صورة ظلية لشخص، ممتلئة" "Silueta de persona, icona plena" "Silueta osoby, vyplněná" "Silhuet af person, udfyldt" "Personensilhouette, gefüllt" "Σιλουέτα ατόμου, γεμισμένο" "Silueta de una persona, con relleno" "Henkilön siluetti, täytetty" "Silhouette de personne, icône pleine" "צללית של אדם, מלאה" "व्यक्ति का छायाचित्र, भरा हुआ" "Silueta osobe, ispunjena" "Személy sziluettje, kitöltött" "Siluet orang, padat" "Sagoma di una persona, piena" "人のシルエット（塗りつぶし）" "채워진 사람 실루엣" "Personsilhuett, fylt" "Silhouet van een persoon, gevuld" "Sylwetka osoby, wypełniona" "Silhueta de pessoa, preenchida" "Siluetă de persoană, plină" "Силуэт человека с заливкой" "Silueta osoby, vyplnená" "Silhueta osebe, zapolnjeno" "Personsilhuett, fylld" "ภาพเงาคน, แบบทึบ" "Kişi silüeti, içi dolu" "Силует людини, із заповненням" "Hình bóng người, được tô kín" "人物剪影，实心" "人像剪影，填滿"
    ]
    "Photo": [
        "Photo" "صورة" "Foto" "Fotka" "Foto" "Foto" "Φωτογραφία" "Foto" "Kuva" "Photo" "תמונה" "तस्वीर" "Fotografija" "Fotó" "Foto" "Foto" "写真" "사진" "Bilde" "Foto" "Zdjęcie" "Foto" "Poză" "Фото" "Fotka" "Fotografija" "Bild" "รูปภาพ" "Fotoğraf" "Фотографія" "Ảnh" "照片" "照片"
    ]
    "Plain text document": [
        "Plain text document" "مستند نص عادي" "Document de text sense format" "Prostý textový dokument" "Almindeligt tekstdokument" "Reines Textdokument" "Έγγραφο απλού κειμένου" "Documento de texto sin formato" "Pelkkä teksti -dokumentti" "Document format texte" "מסמך מלל פשוט" "प्लेन टेक्स्ट दस्तावेज़" "Dokument običnog teksta" "Egyszerű szöveges dokumentum" "Dokumen teks biasa" "Documento di solo testo" "標準テキスト書類" "일반 텍스트 문서" "Dokument med ren tekst" "Platte-tekstdocument" "Dokument tekstowy zwykły" "Documento de texto simples" "Document text simplu" "Документ простого текста" "Dokument s obyčajným textom" "Dokument z navadnim besedilom" "Rent textdokument" "เอกสารข้อความธรรมดา" "Düz metin belgesi" "Простий текстовий документ" "Tài liệu văn bản thuần túy" "纯文本文稿" "純文字文件"
    ]
    "Play": [
        "Play" "تشغيل" "Reprodueix" "Přehrát" "Afspil" "Wiedergeben" "Αναπαραγωγή" "Reproducir" "Toista" "Lire" "הפעלה" "चलाएँ" "Reproduciraj" "Lejátszás" "Putar" "Riproduci" "再生" "재생" "Spill av" "Speel af" "Odtwarzaj" "Reproduzir" "Redare" "Воспроизвести" "Prehrať" "Predvajaj" "Spela upp" "เล่น" "Oynat" "Відтворити" "Phát" "播放" "播放"
    ]
    "Question mark in a circle": [
        "Question mark in a circle" "علامة استفهام داخل دائرة" "Signe d’interrogació dins d’un cercle" "Otazník v kroužku" "Spørgsmålstegn i en cirkel" "Fragezeichen in einem Kreis" "Ερωτηματικό σε κύκλο" "Signo de interrogación dentro de un círculo" "Kysymysmerkki ympyrässä" "Point d’interrogation dans un cercle" "סימן שאלה בתוך עיגול" "वृत्त में प्रश्न चिह्न" "Upitnik u krugu" "Kérdőjel egy körben" "Tanda tanya dalam lingkaran" "Punto interrogativo in un cerchio" "円の中の疑問符" "원 안의 물음표" "Spørsmålstegn i en sirkel" "Vraagteken in een cirkel" "Znak zapytania w kółku" "Ponto de interrogação em um círculo" "Semn de întrebare într‑un cerc" "Вопросительный знак в круге" "Otáznik v kruhu" "Vprašaj v krogu" "Frågetecken i en cirkel" "เครื่องหมายคำถามในวงกลม" "Daire içinde soru işareti" "Знак питання в колі" "Dấu chấm hỏi trong hình tròn" "圆圈中包含问号" "圓圈中的問號"
    ]
    "Refresh": [
        "Refresh" "تحديث" "Actualitza" "Aktualizovat" "Opdater" "Aktualisieren" "Ανανέωση" "Actualizar" "Päivitä" "Actualiser" "ריענון" "रीफ़्रेश करें" "Osvježi" "Frissítés" "Segarkan" "Aggiorna" "更新" "새로 고침" "Oppdater" "Vernieuw" "Odśwież" "Atualizar" "Reîmprospătați" "Обновить" "Osviežiť" "Osveži" "Uppdatera" "ดึงข้อมูลใหม่" "Yenile" "Оновити" "Làm mới" "刷新" "重新整理"
    ]
    "Remove": [
        "Remove" "إزالة" "Elimina" "Odstranit" "Fjern" "Entfernen" "Αφαίρεση" "Eliminar" "Poista" "Supprimer" "הסרה" "हटाएँ" "Ukloni" "Eltávolítás" "Hapus" "Rimuovi" "削除" "제거" "Fjern" "Verwijder" "Usuń" "Remover" "Eliminare" "Удалить" "Odstrániť" "Odstrani" "Ta bort" "เอาออก" "Sil" "Вилучити" "Xóa" "移除" "移除"
    ]
    "Reorder {0}": [
        "Reorder {0}" "إعادة ترتيب {0}" "Reordena {0}" "Uspořádat {0}" "Skift rækkefølge {0}" "{0} neu anordnen" "Αναδιάταξη «{0}»" "Reordenar {0}" "Järjestä {0} uudelleen" "Réorganiser {0}" "שינוי הסדר של {0}" "{0} रीऑर्डर करें" "Razmjesti {0}" "{0} átrendezése" "Urutkan ulang {0}" "Riordina {0}" "{0}を並べ替え" "{0} 재정렬" "Endre rekkefølge på {0}" "Wijzig volgorde {0}" "Przestaw {0}" "Reordenar {0}" "Reordonează {0}" "Изменить порядок {0}" "Preusporiadať {0}" "Preurejanje: {0}" "Ändra ordning på {0}" "เรียง{0}ใหม่" "Yeniden sırala: {0}" "Змінити порядок {0}" "Sắp xếp lại {0}" "对{0}重新排序" "重新排列{0}"
    ]
    "Right": [
        "Right" "اليمين" "Dreta" "Doprava" "Højre" "Rechts" "Δεξιά" "Derecha" "Oikealle" "Droite" "ימין" "दायाँ" "Desno" "Jobb" "Kanan" "Destra" "右" "오른쪽" "Høyre" "Rechts" "W prawo" "Direita" "Dreapta" "Вправо" "Doprava" "Desno" "Höger" "ลูกศรชี้ขวา" "Sağ" "Праворуч" "Bên phải" "向右" "向右"
    ]
    "Search": [
        "Search" "بحث" "Cerca" "Hledat" "Søg" "Suchen" "Αναζήτηση" "Búsqueda" "Etsi" "Rechercher" "חיפוש" "खोजें" "Traži" "Keresés" "Cari" "Cerca" "検索" "검색" "Søk" "Zoek" "Szukaj" "Buscar" "Căutare" "Поиск" "Vyhľadať" "Iskanje" "Sök" "ค้นหา" "Ara" "Пошук" "Tìm kiếm" "搜索" "搜尋"
    ]
    "Selected": [
        "Selected" "محدد" "Marcat" "Vybráno" "Valgt" "Ausgewählt" "Επιλέχθηκε" "Seleccionado" "Valittu" "Sélectionné" "נבחר" "चयनित" "Odabrano" "Kijelölve" "Dipilih" "Selezionato" "選択済み" "선택됨" "Markert" "Geselecteerd" "Zaznaczone" "Selecionado" "Selectat" "Выбрано" "Označené" "Izbrano" "Markerat" "เลือกอยู่" "Seçili" "Вибрано" "Đã chọn" "已选择" "已選取"
    ]
    "Send": [
        "Send" "إرسال" "Envia" "Odeslat" "Send" "Senden" "Αποστολή" "Enviar" "Lähetä" "Envoyer" "שליחה" "भेजें" "Šalji" "Küldés" "Kirim" "Invia" "送信" "보내기" "Send" "Verstuur" "Wyślij" "Enviar" "Trimitere" "Отправить" "Odoslať" "Pošlji" "Skicka" "ส่ง" "Gönder" "Надіслати" "Gửi" "发送" "傳送"
    ]
    "Share": [
        "Share" "مشاركة" "Comparteix" "Sdílet" "Del" "Teilen" "Κοινή χρήση" "Compartir" "Jaa" "Partager" "שיתוף" "शेयर करें" "Dijeli" "Megosztás" "Bagikan" "Condividi" "共有" "공유" "Del" "Deel" "Udostępnij" "Compartilhar" "Partajare" "Поделиться" "Zdieľať" "Deli" "Dela" "แชร์" "Paylaş" "Поширити" "Chia sẻ" "共享" "分享"
    ]
    "Sheet Grabber": [
        "Sheet Grabber" "ملتقط الورقة" "Tirador del full" "Úchyt listu" "Håndtag til ark" "Aufzeichnungsblatt" "Λαβή φύλλου" "Tirador de la hoja" "Sivukaappain" "Poignée de feuille" "ידית גרירה של הגיליון" "शीट ग्रैबर" "Hvataljka za listove" "Lap fogója" "Pengambil Lembar" "Maniglia pannello" "シートグラバー" "시트 손잡이" "Arkhåndtak" "Handgreep voor werkblad" "Uchwyt arkusza" "Capturador de Folhas" "Control foaie" "Точка захвата листа" "Úchyt hárka" "Držalo lista" "Handtag för blad" "ตัวจับแผ่นงาน" "Sayfa Yakalayıcı" "Засіб захоплення аркушів" "Điều khiển bảng" "表单控制柄" "表單控點"
    ]
    "Shopping cart": [
        "Shopping cart" "عربة تسوق" "Carretó d’anar a comprar" "Nákupní vozík" "Indkøbsvogn" "Einkaufswagen" "Καρότσι αγορών" "Carrito de la compra" "Ostoskärry" "Panier d’achats" "עגלת קניות" "शॉपिंग कार्ट" "Kolica za kupovinu" "Bevásárlókocsi" "Keranjang belanja" "Carrello della spesa" "ショッピングカート" "쇼핑 카트" "Handlevogn" "Winkelwagen" "Koszyk" "Carrinho de compras" "Cărucior de cumpărături" "Корзина для\u{a0}покупок" "Nákupný vozík" "Nakupovalni voziček" "Kundvagn" "รถเข็นช้อปปิ้ง" "Alışveriş sepeti" "Магазинний візок" "Giỏ hàng" "购物车" "購物車"
    ]
    "Show": [
        "Show" "إظهار" "Mostra" "Zobrazit" "Udsendelse" "Anzeigen" "Εμφάνιση" "Mostrar" "Näytä" "Afficher" "הצגה" "दिखाएँ" "Prikaži" "Megjelenítés" "Acara" "Mostra" "表示" "보기" "Vis" "Toon" "Pokaż" "Mostrar" "Afișare" "Показать" "Zobraziť" "Prikaži" "Visa" "แสดง" "Göster" "Показати" "Hiển thị" "显示" "顯示"
    ]
    "Show context menu": [
        "Show context menu" "إظهار قائمة السياق" "Mostra el menú contextual" "Zobrazit kontextovou nabídku" "Vis genvejsmenu" "Kontextmenü einblenden" "Εμφάνιση θεματικού μενού" "Mostrar menú contextual" "Näytä kontekstivalikko" "Afficher le menu contextuel" "הצגת התפריט ההקשרי" "प्रासंगिक मेन्यू दिखाएँ" "Prikaži kontekstni izbornik" "Környezetfüggő menü megjelenítése" "Tampilkan menu konteks" "Mostra menu contestuale" "コンテクストメニューを表示" "빠른 메뉴 보기" "Vis kontekstmeny" "Toon contextmenu" "Pokaż menu kontekstowe" "Mostrar menu contextual" "Afișați meniul contextual" "Показать контекстное меню" "Zobraziť kontextové menu" "Prikaži kontekstni meni" "Visa kontextmeny" "แสดงเมนูตามบริบท" "Bağlamsal menüyü göster" "Показати контекстне меню" "Hiển thị menu ngữ cảnh" "显示关联菜单" "顯示特色選單"
    ]
    "Show map": [
        "Show map" "إظهار الخريطة" "Mostra el mapa" "Zobrazit mapu" "Vis kort" "Karte einblenden" "Εμφάνιση χάρτη" "Mostrar mapa" "Näytä kartta" "Afficher sur le plan" "הצגת מפה" "नक़्शा दिखाएँ" "Prikaži kartu" "Térkép megjelenítése" "Tampilkan peta" "Mostra mappa" "地図を表示" "지도 보기" "Vis kart" "Toon kaart" "Pokaż mapę" "Mostrar mapa" "Afișare hartă" "Показать карту" "Zobraziť mapu" "Prikaži zemljevid" "Visa karta" "แสดงแผนที่" "Haritayı göster" "Показати карту" "Hiển thị bản đồ" "显示地图" "顯示地圖"
    ]
    "Song": [
        "Song" "أغنية" "Cançó" "Skladba" "Sang" "Titel" "Τραγούδι" "Canción" "Kappale" "Morceau" "שיר" "गीत" "Pjesma" "Dal" "Lagu" "Brano" "曲" "노래" "Sang" "Nummer" "Utwór" "Música" "Melodie" "Песня" "Skladba" "Skladba" "Låt" "เพลง" "Parça" "Композиція" "Bài hát" "歌曲" "歌曲"
    ]
    "Sparkle": [
        "Sparkle" "شرارة متألقة" "Espurneig" "Jiskření" "Gnist" "Funken" "Λάμψη" "Chispa" "Säihke" "Scintillement" "נצנץ" "जगमगाहट" "Iskra" "Szikra" "Berkilau" "Scintilla" "ぴかぴか" "반짝반짝" "Gnist" "Fonkeling" "Iskrzenie" "Brilho" "Scântei" "Искорка" "Iskrenie" "Iskra" "Glitter" "ประกาย" "Pırıltı" "Блискітка" "Tia lửa" "闪光" "閃光"
    ]
    "Square": [
        "Square" "مربع" "Quadrat" "Čtverec" "Kvadrat" "Quadrat" "Τετράγωνο" "Cuadrado" "Neliö" "Carré" "ריבוע" "वर्ग" "Kvadrat" "Négyzet" "Persegi" "Quadrato" "正方形" "정사각형" "Kvadrat" "Vierkant" "Kwadrat" "Quadrado" "Pătrat" "Квадрат" "Štvorec" "Kvadrat" "Kvadrat" "สี่เหลี่ยมจัตุรัส" "Kare" "Квадрат" "Hình vuông" "正方形" "正方形"
    ]
    "Stop": [
        "Stop" "إيقاف" "Atura" "Zastavit" "Stop" "Stoppen" "Στοπ" "Detener" "Lopeta" "Arrêter" "עצירה" "रोकें" "Zaustavi" "Leállítás" "Hentikan" "Interrompi" "停止" "중단" "Stopp" "Stop" "Zatrzymaj" "Parar" "Oprire" "Остановить" "Zastaviť" "Ustavi" "Stopp" "หยุด" "Durdur" "Зупинити" "Dừng" "停止" "停止"
    ]
    "Tag": [
        "Tag" "علامة" "Etiqueta" "Značka" "Mærke" "Tag" "Ετικέτα" "Etiqueta" "Tunniste" "Étiquette" "תג" "टैग" "Tag" "Címke" "Label" "Contrassegno" "タグ" "태그" "Etikett" "Tag" "Tag" "Etiqueta" "Etichetă" "Тег" "Značka" "Oznaka" "Tagg" "แท็ก" "Etiket" "Мітка" "Thẻ" "标记" "標籤"
    ]
    "Trash": [
        "Trash" "سلة المهملات" "Paperera" "Koš" "Papirkurv" "Papierkorb" "Κάδος" "Papelera" "Roskakori" "Corbeille" "פח" "रद्दी" "Smeće" "Kuka" "Tong sampah" "Cestino" "ゴミ箱" "휴지통" "Papirkurv" "Prullenmand" "Kosz" "Lixo" "Coș" "Корзина" "Kôš" "Smeti" "Papperskorg" "ถังขยะ" "Çöp sepeti" "Смітник" "Xóa" "删除" "垃圾桶"
    ]
    "Two people, filled": [
        "Two people, filled" "شخصان، ممتلئان" "Dues persones, icona plena" "Dvě osoby, vyplněné" "To personer, udfyldt" "Zwei Personen, gefüllt" "Δύο άτομα, γεμισμένο" "Dos personas, con relleno" "Kaksi henkilöä, täytetty" "Deux personnes, icône pleine" "שני אנשים, מלאים" "दो लोग, भरे हुए" "Dvije osobe, ispunjene" "Két ember, kitöltött" "Dua orang, padat" "Due persone, piene" "2人（塗りつぶし）" "채워진 두 사람" "To personer, fylt" "Twee personen, gevuld" "Dwie osoby, wypełnione" "Duas pessoas, preenchidas" "Două persoane, pline" "Два человека, с\u{a0}заливкой" "Dve osoby, vyplnené" "Dve osebi, zapolnjeno" "Två personer, fyllda" "คนสองคน, แบบทึบ" "İki kişi, içi dolu" "Дві людини, із заповненням" "Hai người, được tô kín" "两个人，实心" "兩個人像，填滿"
    ]
    "Up": [
        "Up" "أعلى" "Amunt" "Nahoru" "Op" "Nach oben" "Πάνω" "Arriba" "Ylös" "Vers le haut" "למעלה" "ऊपर" "Gore" "Fel" "Atas" "Su" "上" "위쪽" "Opp" "Omhoog" "W górę" "Para Cima" "Sus" "Вверх" "Nahor" "Gor" "Uppåt" "ลูกศรชี้ขึ้น" "Yukarı" "Угору" "Lên" "向上" "向上"
    ]
    "Up and down Chevrons": [
        "Up and down Chevrons" "شارة رتبة لأعلى وأسفل" "Claudàtors angulars cap amunt i cap avall" "Šipky nahoru a\u{a0}dolů" "Chevroner op og ned" "Auf- und abwärtszeigende Chevrons" "Διάσημα πάνω (Λ) και κάτω (V)" "Corchetes angulares hacia arriba y abajo" "Nuolet ylös ja alas" "Chevrons vers le haut et vers le bas" "סמלי שברון למעלה ולמטה" "ऊपर और नीचे शेवरॉन" "Strelice prema gore i dolje" "Felfelé és lefelé mutató másodlagos idézőjel" "Tanda Pangkat ke atas dan ke bawah" "Frecce verso l’alto e verso il basso" "上向きおよび下向きシェブロン" "V자형 위/아래" "Chevron opp og ned" "Chevron omhoog en omlaag" "Szewrony w górę i w dół" "Chevrons para cima e para baixo" "Vârfuri de săgeată în sus și în jos" "Шевроны вверх и вниз" "Strieška nahor a\u{a0}nadol" "Škarnice, usmerjene gor in dol" "Chevron-symboler uppåt och nedåt" "สัญลักษณ์รูปตัว V ขึ้นกับลง" "Yukarı ve aşağı köşeli ayraç" "Шеврони зі стрілками вгору та вниз" "Dấu chữ V lên và xuống" "V形向上和向下符号" "上下山形符號"
    ]
    "Up-right diagonal arrow": [
        "Up-right diagonal arrow" "سهم قطري لأعلى اليمين" "Fletxa cap amunt i cap a la dreta" "Úhlopříčná šipka doprava nahoru" "Diagonal pil opad og til højre" "Diagonaler Pfeil nach oben rechts" "Πάνω-δεξί διαγώνιο βέλος" "Flecha diagonal hacia arriba a la derecha" "Ylös oikealle osoittava viistonuoli" "Flèche en diagonale pointant vers le haut à droite" "חץ אלכסוני למעלה וימינה" "ऊपर-दायाँ तिरछा ऐरो" "Dijagonalna strelica prema gore i udesno" "Felfelé és jobbra mutató átlós nyíl" "Panah diagonal kanan atas" "Freccia diagonale verso l’alto a destra" "右上向きの斜めの矢印" "오른쪽 위를 향한 대각선 화살표" "Diagonal pil opp til høyre" "Diagonale pijl naar rechtsboven" "Ukośna strzałka skierowana w prawy górny róg" "Seta diagonal para cima e para a direita" "Săgeată diagonală spre dreapta sus" "Диагональная стрелка, указывающая вправо вверх" "Diagonálna šípka nahor a doprava" "Diagonalna puščica navzgor in v desno" "Diagonal pil snett uppåt till höger" "ลูกศรทแยงชี้ขึ้นไปทางขวา" "Sağ üste çapraz ok" "Діагональна стрілка вгору та вправо" "Mũi tên chéo hướng lên bên phải" "右上对角箭头" "向右上對角線箭頭"
    ]
    "Video": [
        "Video" "فيديو" "Vídeo" "Video" "Video" "Video" "Βίντεο" "Vídeo" "Video" "Vidéo" "סרטון" "वीडियो" "Videozapis" "Videó" "Video" "Video" "ビデオ" "비디오" "Video" "Video" "Wideo" "Vídeo" "Video" "Видео" "Video" "Video" "Video" "วิดีโอ" "Video" "Відео" "Video" "视频" "影片"
    ]
    "Volume high": [
        "Volume high" "مستوى صوت مرتفع" "Volum alt" "Vysoká hlasitost" "Lydstyrke høj" "Laut" "Υψηλή ένταση ήχου" "Volumen alto" "Äänenvoimakkuus suuri" "Volume fort" "עוצמה גבוהה" "वॉल्यूम अधिक" "Visoka glasnoća" "Magas hangerő" "Volume tinggi" "Volume alto" "音量 - 大" "음량 높게" "Høyt volum" "Volume hoog" "Głośność wysoka" "Volume alto" "Volum mare" "Большая громкость" "Vysoká hlasitosť" "Visoka glasnost" "Hög volym" "ระดับเสียงดัง" "Ses yüksek" "Висока гучність" "Âm lượng cao" "高音量" "高音量"
    ]
    "Warning": [
        "Warning" "تحذير" "Avís" "Varování" "Advarsel" "Warnung" "Προειδοποίηση" "Advertencia" "Varoitus" "Avertissement" "אזהרה" "चेतावनी" "Upozorenje" "Figyelmeztetés" "Peringatan" "Avviso" "警告" "경고" "Advarsel" "Waarschuwing" "Ostrzeżenie" "Aviso" "Avertisment" "Предупреждение" "Upozornenie" "Opozorilo" "Varning" "คำเตือน" "Uyarı" "Застереження" "Cảnh báo" "警告" "警告"
    ]
    "Water drop": [
        "Water drop" "قطرة ماء" "Gota d’aigua" "Kapka vody" "Vanddråbe" "Wassertropfen" "Σταγόνα νερού" "Gota de agua" "Vesipisara" "Goutte d’eau" "טיפת מים" "पानी की बूँद" "Kap vode" "Vízcsepp" "Tetesan air" "Goccia d’acqua" "水滴" "물방울" "Vanndråpe" "Waterdruppel" "Kropla wody" "Gota de água" "Picătură de apă" "Капля воды" "Kvapka vody" "Vodna kaplja" "Vattendroppe" "หยดน้ำ" "Su damlası" "Крапля води" "Giọt nước" "水滴" "水滴"
    ]
    "Water droplet": [
        "Water droplet" "قطرة ماء" "Gota d’aigua" "Kapka vody" "Vanddråbe" "Wassertropfen" "Σταγόνα νερού" "Gota de agua" "Vesipisara" "Goutte d’eau" "טיפת מים" "पानी की बूँद" "Kapljica vode" "Vízcsepp" "Tetesan air" "Goccia d’acqua" "水滴" "물방울" "Vanndråpe" "Waterdruppel" "Kropla wody" "Gota de água" "Picătură de apă" "Капля воды" "Kvapka vody" "Vodna kapljica" "Vattendroppe" "หยดน้ำ" "Su damlası" "Крапелька води" "Giọt nước" "水滴" "水滴"
    ]
    "Wi-Fi": [
        "Wi-Fi" "Wi-Fi" "Wi‑Fi" "Wi‑Fi" "Wi-Fi" "WLAN" "Wi-Fi" "Wi-Fi" "Wi-Fi" "Wi-Fi" "רשת אלחוטית" "वाई-फ़ाई" "Wi‑Fi" "Wi-Fi" "Wi-Fi" "Wi-Fi" "Wi-Fi" "Wi-Fi" "Wi‑Fi" "Wifi" "Wi‑Fi" "Wi-Fi" "Wi-Fi" "Wi‑Fi" "Wi‑Fi" "Wi-Fi" "Wi-Fi" "Wi‑Fi" "Wi‑Fi" "Wi‑Fi" "Wi-Fi" "Wi-Fi" "Wi-Fi"
    ]
    "Year": [
        "Year" "سنة" "Any" "Rok" "År" "Jahr" "Έτος" "Año" "Vuosi" "Année" "שנה" "वर्ष" "Godina" "Év" "Tahun" "Anno" "年" "연도" "År" "Jaar" "Rok" "Ano" "An" "Год" "Rok" "Leto" "År" "ปี" "Yıl" "Рік" "Năm" "年" "年"
    ]
}
