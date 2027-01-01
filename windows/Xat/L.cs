using Microsoft.UI.Xaml;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat;

/// <summary>The texts of the views: `x:Bind` can read a property, but not call `Texts.T` with a key.</summary>
public static class L
{
    public static string CodeExpired => Texts.T(TextKey.CodeExpired);
    public static string NewCode => Texts.T(TextKey.NewCode);
    public static string LogIn => Texts.T(TextKey.LogIn);
    public static string ChooseChannel => Texts.T(TextKey.ChooseChannel);
    public static string AddMoreChannels => Texts.T(TextKey.AddMoreChannels);
    public static string Channels => Texts.T(TextKey.Channels);
    public static string AddChannel => Texts.T(TextKey.AddChannel);
    public static string ContinueWithChannel => Texts.T(TextKey.ContinueWithChannel);
    public static string Starting => Texts.T(TextKey.Starting);
    public static string Search => Texts.T(TextKey.Search);
    public static string NewChat => Texts.T(TextKey.NewChat);
    public static string NewChatHint => Texts.T(TextKey.NewChatHint);
    public static string Restart => Texts.T(TextKey.Restart);
    public static string CheckForUpdates => Texts.T(TextKey.CheckForUpdates);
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
    public static string WhatsNew => Texts.T(TextKey.WhatsNew);
    public static string CloseNews => Texts.T(TextKey.CloseNews);
    public static string ShowNews => Texts.T(TextKey.ShowNews);
    public static string NewsUnavailable => Texts.T(TextKey.NewsUnavailable);
    public static string Settings => Texts.T(TextKey.Settings);
    public static string Back => Texts.T(TextKey.Back);
    public static string Version => Texts.T(TextKey.Version);
    public static string AppLanguage => Texts.T(TextKey.AppLanguage);
    public static string RestartForLanguage => Texts.T(TextKey.RestartForLanguage);
    public static string LogOut => Texts.T(TextKey.LogOutEllipsis);

    public static string VersionNumber(string version) => Texts.T(TextKey.VersionNumber, version);
    /// <summary>A function in a template cannot give a `bool` to `Visibility`: its code does not compile.</summary>
    public static Visibility ShownWithText(string text) => text.Length > 0 ? Visibility.Visible : Visibility.Collapsed;
    public static string SidebarTip(bool isVisible) => Texts.T(isVisible ? TextKey.HideChats : TextKey.ShowChats) + " (Ctrl+B)";
    public static string RecordTip(bool isPaused) => Texts.T(isPaused ? TextKey.ContinueRecording : TextKey.PauseAndListen);
    /// <summary>`chat` is who wrote the message when it does not say it.</summary>
    public static string ReplyTitle(MessageItem? message, string chat) =>
        Texts.T(TextKey.ReplyingTo, message is { FromMe: true } ? Texts.T(TextKey.You) : message?.SenderName ?? chat);
}
