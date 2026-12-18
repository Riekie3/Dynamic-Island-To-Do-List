using System.Windows;
using System.Windows.Controls;
using System.Windows.Documents;
using TaskIsland.Core.Services;

namespace TaskIsland.App.Controls;

/// <summary>
/// Fills a TextBlock with runs so the words of a search show in the accent colour. Bind <see cref="TitleProperty"/> to the
/// text and <see cref="QueryProperty"/> to the words; with no words the text is one plain run.
/// </summary>
public static class SearchHighlight
{
    public static readonly DependencyProperty TitleProperty = DependencyProperty.RegisterAttached(
        "Title", typeof(string), typeof(SearchHighlight), new PropertyMetadata("", Changed));

    public static readonly DependencyProperty QueryProperty = DependencyProperty.RegisterAttached(
        "Query", typeof(string), typeof(SearchHighlight), new PropertyMetadata("", Changed));

    public static string GetTitle(DependencyObject d) => (string)d.GetValue(TitleProperty);
    public static void SetTitle(DependencyObject d, string v) => d.SetValue(TitleProperty, v);
    public static string GetQuery(DependencyObject d) => (string)d.GetValue(QueryProperty);
    public static void SetQuery(DependencyObject d, string v) => d.SetValue(QueryProperty, v);

    private static void Changed(DependencyObject d, DependencyPropertyChangedEventArgs e)
    {
        if (d is not TextBlock block) return;
        string text = GetTitle(block) ?? "", query = GetQuery(block) ?? "";
        block.Inlines.Clear();
        var pieces = TaskSearch.Matches(text, query);
        if (pieces.Count == 0)
        {
            block.Inlines.Add(new Run(text));
            return;
        }
        int at = 0;
        foreach (var (start, length) in pieces)
        {
            if (start > at) block.Inlines.Add(new Run(text[at..start]));
            var hit = new Run(text.Substring(start, length)) { FontWeight = FontWeights.SemiBold };
            hit.SetResourceReference(TextElement.ForegroundProperty, "AccentBrush");
            block.Inlines.Add(hit);
            at = start + length;
        }
        if (at < text.Length) block.Inlines.Add(new Run(text[at..]));
    }
}
