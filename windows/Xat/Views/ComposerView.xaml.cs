using System;
using System.ComponentModel;
using System.Linq;
using Microsoft.UI.Input;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Windows.Storage.Pickers;
using Windows.System;
using Windows.UI.Core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>Where the message is written, with its files, its link and the message that it answers or edits.</summary>
public sealed partial class ComposerView : UserControl
{
    public ComposerView() => InitializeComponent();

    /// <summary>The conversation sets it before the view loads.</summary>
    public MainViewModel Model
    {
        get;
        set
        {
            field = value;
            Mentions.Model = value.Composer;
            LinkCard.Model = value.Composer.Link;
            Voice.Model = value;
            value.PropertyChanged += OnModelChanged;
            value.Composer.PropertyChanged += OnComposerChanged;
            value.Composer.CursorMoved += MoveCursor;
        }
    } = null!;

    public void FocusDraft() => DraftBox.Focus(FocusState.Programmatic);

    void OnModelChanged(object? sender, PropertyChangedEventArgs e)
    {
        // The first chat also brings the box to the screen, and until then it cannot have the focus.
        if (e.PropertyName == nameof(Model.Selected)) DispatcherQueue.TryEnqueue(FocusDraft);
        // Without the sidebar, the focus may have been in the search box or the list, which are now hidden.
        if (e.PropertyName == nameof(Model.IsSidebarVisible) && !Model.IsSidebarVisible) FocusDraft();
    }

    void OnComposerChanged(object? sender, PropertyChangedEventArgs e)
    {
        var composer = Model.Composer;
        if (e.PropertyName == nameof(composer.ReplyingTo) && composer.IsReplying) FocusDraft();
        if (e.PropertyName == nameof(composer.Editing) && composer.Editing is { } message) MoveCursor(message.Text.Length);
    }

    /// <summary>Once the box has the new text.</summary>
    void MoveCursor(int position) => DispatcherQueue.TryEnqueue(() =>
    {
        FocusDraft();
        DraftBox.SelectionStart = position;
    });

    void OnDraftSelectionChanged(object sender, RoutedEventArgs e) => Model.Composer.MoveCursor(DraftBox.SelectionStart + DraftBox.SelectionLength);

    void OnDraftKeyDown(object sender, KeyRoutedEventArgs e) => e.Handled = (!IsShiftDown && (HandleMentionKey(e.Key) || HandleSendKey(e.Key))) || HandleCancelKey(e.Key);

    static bool IsShiftDown => InputKeyboardSource.GetKeyStateForCurrentThread(VirtualKey.Shift).HasFlag(CoreVirtualKeyStates.Down);

    /// <summary>The keys that drive the list of people to mention, while it is shown.</summary>
    bool HandleMentionKey(VirtualKey key)
    {
        var composer = Model.Composer;
        if (!composer.Mentions.HasSuggestions) return false;
        switch (key)
        {
            case VirtualKey.Up: composer.Mentions.MoveSelection(-1); return true;
            case VirtualKey.Down: composer.Mentions.MoveSelection(1); return true;
            case VirtualKey.Enter or VirtualKey.Tab: composer.Mention(); return true;
            case VirtualKey.Escape: composer.Mentions.Dismiss(); return true;
            default: return false;
        }
    }

    bool HandleSendKey(VirtualKey key)
    {
        if (key != VirtualKey.Enter) return false;
        Model.Composer.Send();
        return true;
    }

    /// <summary>Esc leaves the edit or the reply.</summary>
    bool HandleCancelKey(VirtualKey key)
    {
        var composer = Model.Composer;
        if (key != VirtualKey.Escape || !(composer.IsEditing || composer.IsReplying)) return false;
        composer.CancelEdit();
        composer.CancelReply();
        return true;
    }

    async void OnAttach(object sender, RoutedEventArgs e)
    {
        var picker = new FileOpenPicker { ViewMode = PickerViewMode.Thumbnail, FileTypeFilter = { "*" } };
        // It has to know its window, because it belongs to the time when each app had only one.
        WinRT.Interop.InitializeWithWindow.Initialize(picker, Microsoft.UI.Win32Interop.GetWindowFromWindowId(XamlRoot.ContentIslandEnvironment.AppWindowId));
        var files = await picker.PickMultipleFilesAsync();
        if (files != null) Model.Composer.Attach(files.Select(f => f.Path));
    }

    void OnDetach(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { DataContext: Attachment file }) Model.Composer.Detach(file);
    }
}
