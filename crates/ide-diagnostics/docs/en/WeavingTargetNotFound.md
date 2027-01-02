# Intercepted method not found (WeavingTargetNotFound)

<!-- Блоки выше заполняются автоматически, не трогать -->
## Description

The extension annotations `&Перед`, `&После`, `&Вместо` and `&ИзменениеИКонтроль` name a
method of the extended module. When the module has no such method, for example because the
vendor renamed or removed it, the platform refuses to apply the extension.

The platform compares the name in the annotation letter case included.

A module event may be intercepted in any letter case and although the extended module has
no handler for it, so event names are not reported. Without the extended module nothing is checked.

## Examples

### Wrong

```bsl
// Base method: Процедура Доступный() Экспорт ... КонецПроцедуры

&После("УдаленнаяПроцедура")
Процедура Расш1_Тест()
КонецПроцедуры
```

### Correct

```bsl
&После("Доступный")
Процедура Расш1_Тест()
КонецПроцедуры
```

## Sources

- [1C:Enterprise — Configuration extensions (RU)](https://its.1c.ru/db/v8327doc#bookmark:dev:TI000001535)
