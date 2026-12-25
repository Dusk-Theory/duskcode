# Desktop translations

Copy en.json to a new file named with a lowercase language code, such as de.json.
Translate LANGUAGE_NAME into the language's native name. Keep the keys stable and
preserve placeholders such as {n} and {}. The build checks every catalog and
adds it to Settings → Appearance. English is the fallback for unknown codes.

Use the generated crate::i18n::UI_SEARCH_MODELS.get() style for interface text.
Use shared() only at the view boundary for fixed labels from the shared protocol.
Keep typed input, user content, plugin output and model responses untouched.
