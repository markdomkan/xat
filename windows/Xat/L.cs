using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat;

/// The texts of MainWindow.xaml: `x:Bind` can read a property, but not call `Texts.T` with a key.
public static class L
{
    public static string CodeExpired => Texts.T(TextKey.CodeExpired);
    public static string NewCode => Texts.T(TextKey.NewCode);
    public static string LinkTitle => Texts.T(TextKey.LinkTitle);
    public static string LinkStepOpen => "1. " + Texts.T(TextKey.LinkStepOpen);
    public static string LinkStepDevices => "2. " + Texts.T(TextKey.LinkStepDevices);
    public static string LinkStepScan => "3. " + Texts.T(TextKey.LinkStepScan);
    public static string Search => Texts.T(TextKey.Search);
    public static string Restart => Texts.T(TextKey.Restart);
    public static string SelectChat => Texts.T(TextKey.SelectChat);
    public static string ShowOriginal => Texts.T(TextKey.ShowOriginal);
    public static string AskingPhone => Texts.T(TextKey.AskingPhone);
    public static string SeeWhoReacted => Texts.T(TextKey.SeeWhoReacted);
    public static string EditingMessage => Texts.T(TextKey.EditingMessage);
    public static string CancelEsc => Texts.T(TextKey.CancelEsc);
    public static string CancelReplyEsc => Texts.T(TextKey.CancelReplyEsc);
    public static string SendWithoutPreview => Texts.T(TextKey.SendWithoutPreview);
    public static string AttachHint => Texts.T(TextKey.AttachHint);
    public static string Send => Texts.T(TextKey.Send);
    public static string RecordVoice => Texts.T(TextKey.RecordVoice);
    public static string Discard => Texts.T(TextKey.Discard);
    public static string Listen => Texts.T(TextKey.Listen);
    public static string SendVoice => Texts.T(TextKey.SendVoice);
    public static string React => Texts.T(TextKey.React);
    public static string Settings => Texts.T(TextKey.Settings);
    public static string Back => Texts.T(TextKey.Back);
    public static string Version => Texts.T(TextKey.Version);
    public static string LogOut => Texts.T(TextKey.LogOutEllipsis);
}
