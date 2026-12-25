using System.Globalization;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The texts in the language of the app. They are all in `src/texts.rs`.</summary>
public static class Texts
{
    /// <summary>Call it once, before anything shows a text. Dates and times follow the same language.</summary>
    public static void UseLanguage(string? chosen)
    {
        var system = CultureInfo.CurrentUICulture;
        var (language, fallback) = (chosen ?? system.TwoLetterISOLanguageName) switch
        {
            "ca" => ("ca", "ca-ES"),
            "es" => ("es", "es-ES"),
            _ => ("en", "en-US"),
        };
        XatCoreMethods.SetLanguage(language);
        // The format of the region stays if it is written in that language.
        if (CultureInfo.CurrentCulture.TwoLetterISOLanguageName == language) return;
        var culture = system.TwoLetterISOLanguageName == language ? system : new CultureInfo(fallback);
        CultureInfo.CurrentCulture = culture;
        CultureInfo.DefaultThreadCurrentCulture = culture;
    }

    public static string T(TextKey key) => XatCoreMethods.Localized(key);

    /// <summary>The same, with a value where the text says `{}`.</summary>
    public static string T(TextKey key, string value) => XatCoreMethods.LocalizedWith(key, value);
}
