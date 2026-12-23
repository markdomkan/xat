using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat;

/// The texts of the settings, for XAML.
public static class SettingsTexts
{
    public static string Settings => Texts.T(TextKey.Settings);
    public static string Back => Texts.T(TextKey.Back);
    public static string Version => Texts.T(TextKey.Version);
    public static string LogOut => Texts.T(TextKey.LogOutEllipsis);
}
