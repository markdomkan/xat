using System;
using Microsoft.UI.Xaml;
using Microsoft.Windows.Globalization;
using Microsoft.Windows.AppLifecycle;
using Xat.Platform;
using Xat.ViewModels;

namespace Xat;

/// <summary>The application: it writes down what makes it fail, and opens its only window.</summary>
public partial class App : Application
{
    MainWindow? _window;

    public App()
    {
        InitializeComponent();
        UnhandledException += (_, e) => CrashLog.Write(e.Exception);
        AppDomain.CurrentDomain.UnhandledException += (_, e) => CrashLog.Write(e.ExceptionObject as Exception);
    }

    protected override void OnLaunched(LaunchActivatedEventArgs args)
    {
        var language = new LanguageStore().Read();
        // For the texts of WinUI itself, such as the menu of a text box.
        if (language is not null) ApplicationLanguages.PrimaryLanguageOverride = language;
        Texts.UseLanguage(language);
        _window = new MainWindow();
        _window.Activate();
        // The user opened Xat again: Program.cs passes it here, from a background thread.
        AppInstance.GetCurrent().Activated += (_, _) => _window.DispatcherQueue.TryEnqueue(_window.BringToFront);
    }
}
