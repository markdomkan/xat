namespace Xat.ViewModels;

/// <summary>A file to send with the message.</summary>
public sealed record Attachment(string Path)
{
    public string Name => System.IO.Path.GetFileName(Path);

    public AttachmentKind Kind => System.IO.Path.GetExtension(Path).ToLowerInvariant() switch
    {
        ".jpg" or ".jpeg" or ".png" or ".gif" or ".webp" or ".heic" or ".bmp" => AttachmentKind.Picture,
        ".mp4" or ".mov" or ".mkv" or ".webm" or ".avi" => AttachmentKind.Video,
        ".mp3" or ".ogg" or ".opus" or ".m4a" or ".wav" or ".flac" => AttachmentKind.Audio,
        _ => AttachmentKind.Document,
    };
}
