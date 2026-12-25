using Microsoft.UI.Xaml.Controls;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The people of the group that fit the `@` being typed.</summary>
public sealed partial class MentionList : UserControl
{
    public MentionList() => InitializeComponent();

    /// <summary>The composer sets it before the view loads.</summary>
    public ComposerViewModel Model
    {
        get;
        set
        {
            field = value;
            var mentions = value.Mentions;
            mentions.PropertyChanged += (_, e) =>
            {
                // A new list shows nothing selected until it is told again, once it has its rows.
                if (e.PropertyName is nameof(mentions.SelectedIndex) or nameof(mentions.Suggestions)) DispatcherQueue.TryEnqueue(ShowSelected);
            };
        }
    } = null!;

    void ShowSelected()
    {
        if (!Model.Mentions.HasSuggestions) return;
        People.SelectedIndex = Model.Mentions.SelectedIndex;
        People.ScrollIntoView(People.SelectedItem);
    }

    void OnPersonClicked(object sender, ItemClickEventArgs e) => Model.Mention((MentionCandidate)e.ClickedItem);
}
