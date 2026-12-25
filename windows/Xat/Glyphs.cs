using Xat.ViewModels;

namespace Xat;

/// <summary>The icons of the Segoe Fluent font that the code chooses. The XAML calls these functions in its bindings.</summary>
public static class Glyphs
{
    public const string Add = "\uE710";
    public const string Copy = "\uE8C8";
    public const string Delete = "\uE74D";
    public const string Download = "\uE896";
    public const string Edit = "\uE70F";
    public const string Microphone = "\uE720";
    public const string Music = "\uE8D6";
    public const string React = "\uE76E";
    public const string Reply = "\uE97A";
    public const string Retry = "\uE72C";
    public const string Transcribe = "\uE8E4";
    public const string PlayIcon = "\uE768";
    const string PauseIcon = "\uE769";
    const string AcceptIcon = "\uE73E";
    const string SendIcon = "\uE724";
    const string PictureIcon = "\uEB9F";
    const string VideoIcon = "\uE714";
    const string DocumentIcon = "\uE8A5";

    public static string Play(bool isPlaying) => isPlaying ? PauseIcon : PlayIcon;
    public static string Send(bool isEditing) => isEditing ? AcceptIcon : SendIcon;
    /// <summary>Microphone to go on with a paused note, pause otherwise.</summary>
    public static string Record(bool isPaused) => isPaused ? Microphone : PauseIcon;
    public static string File(AttachmentKind kind) => kind switch
    {
        AttachmentKind.Picture => PictureIcon,
        AttachmentKind.Video => VideoIcon,
        AttachmentKind.Audio => Music,
        _ => DocumentIcon,
    };
}
