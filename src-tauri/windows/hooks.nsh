; "Birlikte aç" (Windows): müzik dosyasına sağ tık → "Birlikte aç → Lyraska".
;
; Bilerek `bundle.fileAssociations` KULLANILMAZ: Tauri'nin APP_ASSOCIATE makrosu her uzantının
; varsayılan sınıfını (HKCU\Software\Classes\.mp3 = ...) kendisine çevirir; kullanıcının
; çaları sessizce değişir. Burada yalnızca "Birlikte aç" listesine girilir (OpenWithProgids) ve
; Lyraska "Varsayılan uygulamalar" listesinde görünür (Capabilities); varsayılanı kullanıcı kendisi
; seçer (Windows 10/11 bunu zaten sorar). Kaldırınca yazılan her anahtar ve değer silinir.
;
; Uzantı listesi `audio::decode::SUPPORTED_EXTENSIONS` ile aynı olmalıdır: `launch.rs` testi
; (uzantilar_kurulum_dosyasiyla_ayni) ikisini karşılaştırır. Yeni biçim eklenince burası da güncellenir.
;
; Yollar SHCTX altındadır: kurulum "currentUser" kipinde HKCU\Software\Classes.
; `${MAINBINARYNAME}` gibi tanımlar bu dosya eklendikten sonra tanımlanır: yalnızca makro gövdelerinde kullanılır.

!define LYRASKA_PROGID "Lyraska.Audio"

!macro LyraskaAddExt EXT
  WriteRegStr SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${LYRASKA_PROGID}" ""
  WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\SupportedTypes" ".${EXT}" ""
  WriteRegStr SHCTX "${MANUPRODUCTKEY}\Capabilities\FileAssociations" ".${EXT}" "${LYRASKA_PROGID}"
!macroend

!macro LyraskaRemoveExt EXT
  DeleteRegValue SHCTX "Software\Classes\.${EXT}\OpenWithProgids" "${LYRASKA_PROGID}"
  ; Başka uygulama kalmadıysa boşalan anahtar da gider (dolu anahtara dokunulmaz).
  DeleteRegKey /ifempty SHCTX "Software\Classes\.${EXT}\OpenWithProgids"
!macroend

; Her uzantı için `ACTION` makrosunu çağırır.
!macro LyraskaEachExt ACTION
  !insertmacro ${ACTION} "mp3"
  !insertmacro ${ACTION} "flac"
  !insertmacro ${ACTION} "wav"
  !insertmacro ${ACTION} "wave"
  !insertmacro ${ACTION} "aif"
  !insertmacro ${ACTION} "aiff"
  !insertmacro ${ACTION} "aifc"
  !insertmacro ${ACTION} "ogg"
  !insertmacro ${ACTION} "oga"
  !insertmacro ${ACTION} "m4a"
  !insertmacro ${ACTION} "m4b"
  !insertmacro ${ACTION} "mp4"
  !insertmacro ${ACTION} "aac"
  !insertmacro ${ACTION} "caf"
  !insertmacro ${ACTION} "mka"
  !insertmacro ${ACTION} "webm"
  !insertmacro ${ACTION} "opus"
!macroend

!macro NSIS_HOOK_POSTINSTALL
  ; Dosya sınıfı: sağ tıkta "Lyraska ile aç" ve simge. Dosya yolu tırnaklı verilir.
  WriteRegStr SHCTX "Software\Classes\${LYRASKA_PROGID}" "" "Lyraska müzik dosyası"
  WriteRegStr SHCTX "Software\Classes\${LYRASKA_PROGID}" "FriendlyTypeName" "Lyraska müzik dosyası"
  WriteRegStr SHCTX "Software\Classes\${LYRASKA_PROGID}\DefaultIcon" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\",0"
  WriteRegStr SHCTX "Software\Classes\${LYRASKA_PROGID}\shell" "" "open"
  WriteRegStr SHCTX "Software\Classes\${LYRASKA_PROGID}\shell\open" "" "Lyraska ile aç"
  WriteRegStr SHCTX "Software\Classes\${LYRASKA_PROGID}\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  ; "Birlikte aç" listesinde görünen ad (yoksa Windows exe'nin dosya açıklamasını gösterir).
  WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe" "FriendlyAppName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe\shell\open\command" "" "$\"$INSTDIR\${MAINBINARYNAME}.exe$\" $\"%1$\""
  ; "Varsayılan uygulamalar" ayarında Lyraska görünsün (seçmek kullanıcıya kalır).
  WriteRegStr SHCTX "${MANUPRODUCTKEY}\Capabilities" "ApplicationName" "${PRODUCTNAME}"
  WriteRegStr SHCTX "${MANUPRODUCTKEY}\Capabilities" "ApplicationDescription" "Görselleri şarkıyı önceden bilen müzik çalar"
  WriteRegStr SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}" "${MANUPRODUCTKEY}\Capabilities"
  !insertmacro LyraskaEachExt LyraskaAddExt
  !insertmacro UPDATEFILEASSOC
!macroend

!macro NSIS_HOOK_POSTUNINSTALL
  !insertmacro LyraskaEachExt LyraskaRemoveExt
  DeleteRegKey SHCTX "Software\Classes\${LYRASKA_PROGID}"
  DeleteRegKey SHCTX "Software\Classes\Applications\${MAINBINARYNAME}.exe"
  DeleteRegValue SHCTX "Software\RegisteredApplications" "${PRODUCTNAME}"
  DeleteRegKey SHCTX "${MANUPRODUCTKEY}\Capabilities"
  !insertmacro UPDATEFILEASSOC
!macroend
