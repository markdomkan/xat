namespace Xat.ViewModels;

/// <summary>The chat on screen. The view models share it, and only `MainViewModel` changes it.</summary>
public sealed class OpenChat
{
    /// <summary>`null` when no chat is open.</summary>
    public string? Id { get; set; }
}
