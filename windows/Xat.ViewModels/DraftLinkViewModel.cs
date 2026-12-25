using System;
using System.Threading.Tasks;
using CommunityToolkit.Mvvm.ComponentModel;
using uniffi.xat_core;

namespace Xat.ViewModels;

/// <summary>The preview card of the first link in the draft, sent with the message unless dismissed.</summary>
public sealed partial class DraftLinkViewModel(ICore core, OpenChat openChat) : ObservableObject
{
    static readonly TimeSpan TypingPause = TimeSpan.FromMilliseconds(600);

    /// <summary>Counts the changes of the text, to know if there was another one after a pause.</summary>
    int _changes;
    /// <summary>Link whose card the user closed with ✕; it goes out as plain text.</summary>
    string? _dismissed;
    /// <summary>The text where the link is. `null` when what is being written has no card.</summary>
    string? _text;

    [ObservableProperty]
    [NotifyPropertyChangedFor(nameof(IsVisible), nameof(IsLoading), nameof(Title), nameof(Description),
        nameof(HasDescription), nameof(Domain), nameof(Thumbnail), nameof(HasThumbnail))]
    public partial DraftLink? Card { get; private set; }

    public bool IsVisible => Card != null;
    public bool IsLoading => Card is { Preview: null };
    public string Title => Card?.Preview switch
    {
        null => Texts.T(TextKey.LoadingPreview),
        { Title: "" } untitled => untitled.Domain,
        var preview => preview.Title,
    };
    public string Description => Card?.Preview?.Description ?? "";
    public bool HasDescription => Description.Length > 0;
    public string Domain => Card?.Preview?.Domain ?? "";
    public string? Thumbnail => Card?.Preview?.ThumbPath;
    public bool HasThumbnail => Thumbnail != null;

    public void StartOver()
    {
        _dismissed = null;
        Show(null);
    }

    /// <summary>Look for the link in this text.</summary>
    public void Show(string? text)
    {
        _text = text;
        Refresh();
    }

    /// <summary>Build the preview after a short pause in typing, not on every key.</summary>
    public void Typed(string? text)
    {
        Show(text);
        _ = FetchAfterPause(++_changes);
    }

    async Task FetchAfterPause(int change)
    {
        await Task.Delay(TypingPause);
        if (change == _changes) Refresh(fetch: true);
    }

    public void Refresh() => Refresh(fetch: false);

    void Refresh(bool fetch)
    {
        var fresh = _text is string text ? Find(text, fetch) : null;
        Card = fresh?.Link == _dismissed ? null : fresh;
    }

    DraftLink? Find(string text, bool fetch) => openChat.Id is string chat ? core.ComposerLink(chat, text, fetch) : null;

    /// <summary>✕ on the card: send this link without a preview.</summary>
    public void Dismiss()
    {
        _dismissed = Card?.Link;
        Card = null;
    }

    /// <summary>Whether this text, about to be sent, goes with its card.</summary>
    public bool IsWantedIn(string text) => _dismissed == null || Find(text, fetch: false)?.Link != _dismissed;
}
