using Microsoft.UI.Text;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Documents;
using Xat.ViewModels;

namespace Xat.Views;

/// <summary>The text of a bubble, with the people it mentions standing out.</summary>
public static class RichText
{
    public static readonly DependencyProperty MessageProperty = DependencyProperty.RegisterAttached(
        "Message", typeof(object), typeof(RichText), new PropertyMetadata(null, OnMessageChanged));

    public static object? GetMessage(TextBlock block) => block.GetValue(MessageProperty);
    public static void SetMessage(TextBlock block, object? row) => block.SetValue(MessageProperty, row);

    static void OnMessageChanged(DependencyObject target, DependencyPropertyChangedEventArgs e)
    {
        if (target is not TextBlock block) return;
        block.Inlines.Clear();
        if (e.NewValue is not MessageRow row) return;
        foreach (var (text, isMention) in row.TextParts)
        {
            var run = new Run { Text = text };
            if (isMention)
            {
                run.FontWeight = FontWeights.SemiBold;
                // On the green bubble the text is already white.
                if (!row.IsOnGreen) run.Foreground = Theme.Accent;
            }
            block.Inlines.Add(run);
        }
    }
}
