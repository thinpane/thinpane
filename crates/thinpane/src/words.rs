//! The few words that apps show without having written them, in the user's language: the
//! menu's, and those of alerts.

use std::sync::LazyLock;

use icu_locale::{LanguageIdentifier, LocaleExpander};
use serde::Serialize;
use thinpane_native::Module;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Words {
    pub cut: &'static str,
    pub copy: &'static str,
    pub paste: &'static str,
    #[serde(rename = "selectAll")]
    pub select_all: &'static str,
    ok: &'static str,
    cancel: &'static str,
    /// The name someone signs in with.
    login: &'static str,
    password: &'static str,
}

/// In the order of `Words`, starting with what everyone else gets.
#[rustfmt::skip]
const TRANSLATIONS: [(&str, [&str; 8]); 31] = [
    ("en", ["Cut", "Copy", "Paste", "Select All", "OK", "Cancel", "Login", "Password"]),
    ("ar", ["قص", "نسخ", "لصق", "تحديد الكل", "موافق", "إلغاء", "اسم المستخدم", "كلمة المرور"]),
    ("cs", ["Vyjmout", "Kopírovat", "Vložit", "Vybrat vše", "OK", "Zrušit", "Uživatelské jméno", "Heslo"]),
    ("da", ["Klip", "Kopiér", "Indsæt", "Markér alt", "OK", "Annullér", "Brugernavn", "Adgangskode"]),
    ("de", ["Ausschneiden", "Kopieren", "Einfügen", "Alles auswählen", "OK", "Abbrechen", "Benutzername", "Passwort"]),
    ("el", ["Αποκοπή", "Αντιγραφή", "Επικόλληση", "Επιλογή όλων", "OK", "Ακύρωση", "Όνομα χρήστη", "Κωδικός πρόσβασης"]),
    ("es", ["Cortar", "Copiar", "Pegar", "Seleccionar todo", "Aceptar", "Cancelar", "Usuario", "Contraseña"]),
    ("fa", ["برش", "رونوشت", "چسباندن", "انتخاب همه", "تأیید", "انصراف", "نام کاربری", "گذرواژه"]),
    ("fi", ["Leikkaa", "Kopioi", "Liitä", "Valitse kaikki", "OK", "Peru", "Käyttäjätunnus", "Salasana"]),
    ("fr", ["Couper", "Copier", "Coller", "Tout sélectionner", "OK", "Annuler", "Identifiant", "Mot de passe"]),
    ("he", ["גזירה", "העתקה", "הדבקה", "בחירת הכול", "אישור", "ביטול", "שם משתמש", "סיסמה"]),
    ("hi", ["काटें", "कॉपी करें", "चिपकाएं", "सभी चुनें", "ठीक है", "रद्द करें", "उपयोगकर्ता नाम", "पासवर्ड"]),
    ("hu", ["Kivágás", "Másolás", "Beillesztés", "Összes kijelölése", "OK", "Mégse", "Felhasználónév", "Jelszó"]),
    ("id", ["Potong", "Salin", "Tempel", "Pilih Semua", "OK", "Batal", "Nama pengguna", "Kata sandi"]),
    ("it", ["Taglia", "Copia", "Incolla", "Seleziona tutto", "OK", "Annulla", "Nome utente", "Password"]),
    ("ja", ["切り取り", "コピー", "貼り付け", "すべて選択", "OK", "キャンセル", "ユーザー名", "パスワード"]),
    ("ko", ["잘라내기", "복사", "붙여넣기", "모두 선택", "확인", "취소", "사용자 이름", "비밀번호"]),
    ("nb", ["Klipp ut", "Kopier", "Lim inn", "Velg alt", "OK", "Avbryt", "Brukernavn", "Passord"]),
    ("nl", ["Knippen", "Kopiëren", "Plakken", "Alles selecteren", "OK", "Annuleren", "Gebruikersnaam", "Wachtwoord"]),
    ("pl", ["Wytnij", "Kopiuj", "Wklej", "Zaznacz wszystko", "OK", "Anuluj", "Nazwa użytkownika", "Hasło"]),
    ("pt", ["Recortar", "Copiar", "Colar", "Selecionar tudo", "OK", "Cancelar", "Usuário", "Senha"]),
    ("pt-PT", ["Cortar", "Copiar", "Colar", "Selecionar tudo", "OK", "Cancelar", "Utilizador", "Palavra-passe"]),
    ("ro", ["Taie", "Copiază", "Lipește", "Selectează tot", "OK", "Anulează", "Nume de utilizator", "Parolă"]),
    ("ru", ["Вырезать", "Копировать", "Вставить", "Выделить всё", "ОК", "Отмена", "Имя пользователя", "Пароль"]),
    ("sv", ["Klipp ut", "Kopiera", "Klistra in", "Markera allt", "OK", "Avbryt", "Användarnamn", "Lösenord"]),
    ("th", ["ตัด", "คัดลอก", "วาง", "เลือกทั้งหมด", "ตกลง", "ยกเลิก", "ชื่อผู้ใช้", "รหัสผ่าน"]),
    ("tr", ["Kes", "Kopyala", "Yapıştır", "Tümünü Seç", "Tamam", "İptal", "Kullanıcı adı", "Parola"]),
    ("uk", ["Вирізати", "Копіювати", "Вставити", "Виділити все", "Гаразд", "Скасувати", "Ім’я користувача", "Пароль"]),
    ("vi", ["Cắt", "Sao chép", "Dán", "Chọn tất cả", "OK", "Hủy", "Tên người dùng", "Mật khẩu"]),
    ("zh-Hans", ["剪切", "复制", "粘贴", "全选", "确定", "取消", "用户名", "密码"]),
    ("zh-Hant", ["剪下", "複製", "貼上", "全選", "確定", "取消", "使用者名稱", "密碼"]),
];

/// The user's, which are the same as long as the app runs.
pub static WORDS: LazyLock<Words> = LazyLock::new(|| translate(sys_locale::get_locales()));

/// In the first of the languages that there are translations for.
fn translate(languages: impl Iterator<Item = String>) -> Words {
    let expander = LocaleExpander::new_common();
    let mut translations = languages.filter_map(|language| {
        let name = translation_name(&language, &expander)?;
        TRANSLATIONS.iter().find(|(other, _)| *other == name)
    });
    let (_, words) = translations.next().unwrap_or(&TRANSLATIONS[0]);
    let [cut, copy, paste, select_all, ok, cancel, login, password] = *words;
    Words {
        cut,
        copy,
        paste,
        select_all,
        ok,
        cancel,
        login,
        password,
    }
}

/// What a language is called in the table.
fn translation_name(language: &str, expander: &LocaleExpander) -> Option<String> {
    let mut language = LanguageIdentifier::try_from_str(language).ok()?;
    // Finds the script of `zh-TW`, and the region of `pt`.
    expander.maximize(&mut language);
    let name = language.language.to_string();
    let script = language.script?.to_string();
    let region = language.region?.to_string();
    Some(match name.as_str() {
        "zh" => format!("zh-{script}"),
        "pt" if region != "BR" => "pt-PT".to_owned(),
        // Both ways to write Norwegian, of which this one is understood by all.
        "no" | "nn" => "nb".to_owned(),
        _ => name,
    })
}

/// What alerts get them from.
pub fn module() -> Module {
    Module::new("ThinpaneWords").function("getConstants", || Ok(*WORDS))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_users_language() {
        let paste = |languages: &[&str]| {
            let languages = languages.iter().map(|&language| language.to_owned());
            translate(languages).paste
        };
        for (language, expected) in [
            ("it-IT", "Incolla"),
            ("de", "Einfügen"),
            ("no-NO", "Lim inn"),
            ("zh-CN", "粘贴"),
            ("zh-TW", "貼上"),
            ("zh-HK", "貼上"),
            ("zh-Hant-CN", "貼上"),
        ] {
            assert_eq!(paste(&[language]), expected, "{language}");
        }
        assert_eq!(paste(&["sw-KE", "fr-FR", "en"]), "Coller");
        assert_eq!(paste(&["en-GB", "it"]), "Paste");
        for unknown in ["sw", "C", "POSIX", ""] {
            assert_eq!(paste(&[unknown]), "Paste");
        }
        let password = |language: &str| translate([language.to_owned()].into_iter()).password;
        assert_eq!(password("pt-BR"), "Senha");
        assert_eq!(password("pt"), "Senha");
        assert_eq!(password("pt-AO"), "Palavra-passe");
    }
}
