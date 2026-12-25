using System;
using System.Threading.Tasks;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using uniffi.xat_core;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>Asks who to delete a message for, and deletes it.</summary>
static class DeleteDialog
{
    public static async Task Ask(XamlRoot root, ConversationViewModel conversation, MessageRow message)
    {
        var isForEveryone = message.Item.CanDeleteForEveryone;
        var dialog = new ContentDialog
        {
            XamlRoot = root,
            Title = Texts.T(TextKey.DeleteTitle),
            Content = Texts.T(isForEveryone ? TextKey.DeleteChoice : TextKey.DeleteHereOnly),
            PrimaryButtonText = isForEveryone ? Texts.T(TextKey.DeleteForEveryone) : "",
            SecondaryButtonText = Texts.T(TextKey.DeleteForMe),
            CloseButtonText = Texts.T(TextKey.Cancel),
            DefaultButton = ContentDialogButton.Close,
        };
        switch (await dialog.ShowAsync())
        {
            case ContentDialogResult.Primary: conversation.DeleteForEveryone(message); break;
            case ContentDialogResult.Secondary: conversation.DeleteForMe(message); break;
        }
    }
}
