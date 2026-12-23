# Where every binding of the panel went

Each `{Binding X}` of `Views/PanelView.xaml` and `Views/TaskRow.xaml`, and the field of the `panel` message (or the
command) that stands for it. `rust/tools/check-bindings.py` fails when one is missing.

| Binding | In the message |
|---|---|
| `Tasks` | rows |
| `Chips` | chips |
| `Name` | chips[].name, card.delete_list.targets[].name, rows[].edit.lists[].name, card.list_editor.name |
| `Count` | chips[].count, card.week.bars[].count |
| `ColorBrush` | chips[].color |
| `IsAll` | chips[].is_all |
| `IsToday` | chips[].is_today, card.week.bars[].today |
| `IsBuiltIn` | chips[].built_in |
| `IsSelected` | chips[].selected, rows[].edit.lists[].selected, rows[].edit.repeats[].selected, card.list_editor.swatches[].selected |
| `SelectListCommand` | command select_list |
| `NewListCommand` | command card_new_list |
| `HasOverlay` | card (present or not) |
| `ScopeOutstanding` | header.outstanding |
| `OpenWeekCommand` | command open_week |
| `ClearCompletedCommand` | command clear_completed |
| `StartSearchCommand` | command start_search |
| `EndSearchCommand` | command end_search |
| `IsSearching` | search.on |
| `SearchText` | search.text, command search_text |
| `HighlightQuery` | rows[].marks, rows[].steps[].marks |
| `NewTitle` | quick_add.text, command new_title |
| `AddCommand` | command add |
| `NewPriority` | quick_add.priority |
| `CyclePriorityCommand` | command cycle_priority |
| `SetPriorityCommand` | command set_priority |
| `ShowQuickAddList` | quick_add.show_list |
| `QuickAddListName` | quick_add.list_name |
| `QuickAddListBrush` | quick_add.list_color |
| `HasTypedDate` | typed_date (present or not) |
| `TypedDateText` | typed_date |
| `IgnoreTypedDateCommand` | command ignore_typed_date |
| `IsEmpty` | empty (present or not) |
| `EmptyTitle` | empty.title |
| `EmptyHint` | empty.hint |
| `FooterText` | footer.text |
| `SetFilterCommand` | command set_filter; the selected one is filter |
| `ReminderBarText` | bars.reminder.text |
| `ReminderBarCanDone` | bars.reminder.can_done |
| `ReminderBarCanSnooze` | bars.reminder.can_snooze |
| `ReminderBarDoneCommand` | command reminder_done |
| `ReminderBarSnoozeCommand` | command reminder_snooze |
| `DismissReminderBarCommand` | command dismiss_reminder |
| `UndoText` | bars.undo.text |
| `UndoCommand` | command undo |
| `NoticeText` | bars.notice.text |
| `NoticeIsError` | bars.notice.error |
| `HasNoticeAction` | bars.notice.action (present or not) |
| `NoticeActionText` | bars.notice.action |
| `NoticeActionCommand` | command notice_action |
| `DismissNoticeCommand` | command dismiss_notice |
| `ListEditor` | card.list_editor |
| `Title` | card.list_editor.title, card.confirm.title, card.week.title, rows[].title |
| `Swatches` | card.list_editor.swatches |
| `Brush` | card.list_editor.swatches[].color, card.delete_list.targets[].color, rows[].edit.lists[].color |
| `Hex` | card.list_editor.swatches[].color |
| `PickSwatchCommand` | command pick_swatch |
| `Error` | card.list_editor.error |
| `ConfirmText` | card.list_editor.confirm, card.confirm.confirm |
| `CancelOverlayCommand` | command cancel_overlay |
| `SaveListEditorCommand` | command save_list_editor |
| `DeleteList` | card.delete_list |
| `Question` | card.delete_list.question |
| `HasTasks` | card.delete_list.has_tasks |
| `MoveTasks` | card.delete_list.move_tasks |
| `MoveText` | card.delete_list.move_text |
| `DeleteTasks` | card.delete_list.delete_tasks |
| `DeleteText` | card.delete_list.delete_text |
| `Targets` | card.delete_list.targets |
| `ChooseTargetCommand` | command choose_target |
| `ChooseMoveCommand` | command choose_move |
| `ChooseDeleteCommand` | command choose_delete |
| `ConfirmDeleteListCommand` | command confirm_delete_list |
| `Confirm` | card.confirm |
| `Message` | card.confirm.message |
| `CancelText` | card.confirm.cancel |
| `IsDestructive` | card.confirm.danger |
| `IsNotDestructive` | card.confirm.danger (false) |
| `ConfirmNoCommand` | command confirm_no |
| `ConfirmYesCommand` | command confirm_yes |
| `Week` | card.week |
| `Range` | card.week.range |
| `Headline` | card.week.headline |
| `Bars` | card.week.bars |
| `Height` | card.week.bars[].height |
| `Letter` | card.week.bars[].letter |
| `Label` | card.week.bars[].label, rows[].edit.repeats[].label |
| `HasStreak` | card.week.streak (present or not) |
| `StreakText` | card.week.streak |
| `HasFocus` | card.week.focus (present or not) |
| `FocusText` | card.week.focus |
| `HasNote` | card.week.note (present or not) |
| `Note` | card.week.note |
| `CanGoEarlier` | card.week.can_go_earlier |
| `CanGoLater` | card.week.can_go_later |
| `EarlierCommand` | command week_earlier |
| `LaterCommand` | command week_later |
| `CloseCommand` | command close_week |
| `IsCompleted` | rows[].done, command tick |
| `IsOpenTask` | rows[].done (false) |
| `IsOverdue` | rows[].overdue |
| `IsEditing` | rows[].edit (present or not) |
| `Priority` | rows[].priority |
| `HasDue` | rows[].due (present or not) |
| `DueText` | rows[].due |
| `HasSnooze` | rows[].snooze (present or not) |
| `SnoozeText` | rows[].snooze |
| `HasRepeat` | rows[].repeat (present or not) |
| `RepeatText` | rows[].repeat |
| `ListName` | rows[].list_name |
| `ListBrush` | rows[].list_color |
| `ShowListName` | rows[].show_list |
| `ShowMetaLine` | rows[].show_meta |
| `GroupHeading` | rows[].heading |
| `HasGroupHeading` | rows[].heading (not empty) |
| `HasSteps` | rows[].has_steps |
| `StepsLabel` | rows[].steps_label |
| `StepsAutomationName` | rows[].steps_name |
| `IsStepsExpanded` | rows[].expanded |
| `StepRows` | rows[].steps |
| `IsDone` | rows[].steps[].done, rows[].edit.steps[].done, commands tick_step and step_draft_done |
| `ToggleStepsCommand` | command toggle_steps |
| `EditCommand` | command begin_edit |
| `DeleteCommand` | command delete |
| `StartFocusCommand` | command start_focus |
| `SaveAndStartFocusCommand` | command save_and_focus |
| `SaveEditCommand` | command save_edit |
| `CancelEditCommand` | command cancel_edit |
| `EditTitle` | rows[].edit.title, command edit_text |
| `EditNotes` | rows[].edit.notes, command edit_text |
| `EditTime` | rows[].edit.time, command edit_text |
| `EditDateText` | rows[].edit.date_text (the date itself: rows[].edit.date) |
| `EditError` | rows[].edit.error |
| `EditSteps` | rows[].edit.steps |
| `ListChoices` | rows[].edit.lists |
| `RepeatChoices` | rows[].edit.repeats |
| `ChooseListCommand` | command set_edit_list |
| `SetEditRepeatCommand` | command set_edit_repeat |
| `SetEditPriorityCommand` | command set_edit_priority |
| `IsEditHigh` | rows[].edit.priority |
| `IsEditMedium` | rows[].edit.priority |
| `IsEditLow` | rows[].edit.priority |
| `ClearDueCommand` | command clear_due |

Bindings that are only about the view itself (`ElementName`, `ActualWidth`, `IsMouseOver`, `IsKeyboardFocusWithin`, `{Binding}`)
need no field. Not from a binding, but in the message: `pill` (the notch), `footer.fraction` (the progress line),
`scope` (dragging), `rows[].play_enter`, `bars.focus` (the focus pill, which the window code fills in C#).
