// Compiled into the executable so the settings window needs no external assets.
internal sealed partial class Settings {
    const string Theme = @"
<ResourceDictionary xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml'>
  <Style TargetType='TabControl'>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='TabControl'>
          <DockPanel>
            <Border DockPanel.Dock='Top' Padding='24,0,24,0' Background='Transparent' BorderThickness='0,0,0,1' BorderBrush='#25FFFFFF'>
              <StackPanel Orientation='Horizontal' IsItemsHost='True' KeyboardNavigation.DirectionalNavigation='Cycle'/>
            </Border>
            <ContentPresenter x:Name='PART_SelectedContentHost' ContentSource='SelectedContent'/>
          </DockPanel>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='TabItem'>
    <Setter Property='Foreground' Value='#C3CDDA'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='TabItem'>
          <Grid Background='Transparent' Height='42' Margin='0,0,22,0' Cursor='Hand'>
            <Border x:Name='hover' CornerRadius='1.5' Height='3' VerticalAlignment='Bottom'/>
            <ContentPresenter ContentSource='Header' Margin='6,0,6,2' HorizontalAlignment='Center' VerticalAlignment='Center'/>

          </Grid>
          <ControlTemplate.Triggers>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='hover' Property='Background' Value='#70FFFFFF'/></Trigger>
            <Trigger Property='IsSelected' Value='True'>
              <Setter Property='Foreground' Value='#FFFFFF'/>
              <Setter Property='FontWeight' Value='SemiBold'/>
              <Setter TargetName='hover' Property='Background' Value='#A8D9FF'/>
            </Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='RadioButton'>
    <Setter Property='Foreground' Value='#DDE7F2'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='RadioButton'>
          <Border x:Name='tile' Background='Transparent' CornerRadius='6'>
            <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center'/>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='tile' Property='Background' Value='#18FFFFFF'/></Trigger>
            <Trigger Property='IsChecked' Value='True'>
              <Setter TargetName='tile' Property='Background' Value='#E7F2FC'/>
              <Setter Property='Foreground' Value='#13293C'/>
              <Setter Property='FontWeight' Value='SemiBold'/>
              <Setter TargetName='tile' Property='Effect'>
                <Setter.Value><DropShadowEffect BlurRadius='4' ShadowDepth='1' Color='#25221F' Opacity='.16'/></Setter.Value>
              </Setter>
            </Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='Button'>
    <Setter Property='Foreground' Value='#F7FAFF'/>
    <Setter Property='Background' Value='#14FFFFFF'/>
    <Setter Property='BorderBrush' Value='#35FFFFFF'/>
    <Setter Property='BorderThickness' Value='1'/>
    <Setter Property='Padding' Value='12,4'/>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='Button'>
          <Grid>
            <Border CornerRadius='8' BorderThickness='{TemplateBinding BorderThickness}' BorderBrush='{TemplateBinding BorderBrush}' Background='{TemplateBinding Background}'/>
            <Border x:Name='shade' CornerRadius='8'/>
            <ContentPresenter HorizontalAlignment='Center' VerticalAlignment='Center' Margin='{TemplateBinding Padding}' RecognizesAccessKey='True'/>
          </Grid>
          <ControlTemplate.Triggers>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='shade' Property='Background' Value='#16FFFFFF'/></Trigger>
            <Trigger Property='IsPressed' Value='True'><Setter TargetName='shade' Property='Background' Value='#21000000'/></Trigger>
            <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='.48'/></Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='CheckBox'>
    <Setter Property='Cursor' Value='Hand'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='CheckBox'>
          <Grid Background='Transparent' MinHeight='39'>
            <Grid.ColumnDefinitions><ColumnDefinition/><ColumnDefinition Width='46'/></Grid.ColumnDefinitions>
            <ContentPresenter VerticalAlignment='Center'/>
            <Border Grid.Column='1' x:Name='track' Width='40' Height='22' Background='#45FFFFFF' CornerRadius='11' HorizontalAlignment='Right'>
              <Ellipse x:Name='thumb' Width='16' Height='16' Fill='White' HorizontalAlignment='Left' Margin='3'/>
            </Border>
          </Grid>
          <ControlTemplate.Triggers>
            <Trigger Property='IsChecked' Value='True'>
              <Setter TargetName='track' Property='Background' Value='#A8D9FF'/>
              <Setter TargetName='track' Property='BorderBrush' Value='#A8D9FF'/>
              <Setter TargetName='thumb' Property='Fill' Value='#16334B'/>
              <Setter TargetName='thumb' Property='HorizontalAlignment' Value='Right'/>
            </Trigger>
            <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='track' Property='Opacity' Value='.8'/></Trigger>
            <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='.48'/></Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='TextBox'>
    <Setter Property='CaretBrush' Value='White'/>
    <Setter Property='Foreground' Value='#F7FAFF'/>
    <Setter Property='BorderBrush' Value='#35FFFFFF'/>
    <Setter Property='Background' Value='#30000000'/>
    <Setter Property='BorderThickness' Value='1'/>
    <Setter Property='Padding' Value='8,4'/>
    <Setter Property='MinHeight' Value='32'/>
    <Setter Property='VerticalContentAlignment' Value='Center'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='TextBox'>
          <Border x:Name='box' Background='{TemplateBinding Background}' BorderBrush='{TemplateBinding BorderBrush}' BorderThickness='{TemplateBinding BorderThickness}' CornerRadius='8'>
            <ScrollViewer x:Name='PART_ContentHost'/>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property='IsKeyboardFocusWithin' Value='True'><Setter TargetName='box' Property='BorderBrush' Value='#A8D9FF'/></Trigger>
            <Trigger Property='IsEnabled' Value='False'><Setter Property='Opacity' Value='.48'/></Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='ComboBox'>
    <Setter Property='Foreground' Value='#F7FAFF'/>
    <Setter Property='MaxDropDownHeight' Value='240'/>
    <Setter Property='MinHeight' Value='32'/>
    <Setter Property='ScrollViewer.HorizontalScrollBarVisibility' Value='Disabled'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='ComboBox'>
          <Grid>
            <ToggleButton Focusable='False' ClickMode='Press' Cursor='Hand' IsChecked='{Binding IsDropDownOpen,RelativeSource={RelativeSource TemplatedParent},Mode=TwoWay}'>
              <ToggleButton.Template>
                <ControlTemplate TargetType='ToggleButton'>
                  <Border x:Name='box' BorderBrush='#35FFFFFF' BorderThickness='1' Background='#30000000' CornerRadius='8'>
                    <Path Data='M0,0 L4,4 L8,0' Stroke='#DDE7F2' StrokeThickness='1.4' HorizontalAlignment='Right' VerticalAlignment='Center' Margin='9'/>
                  </Border>
                  <ControlTemplate.Triggers>
                    <Trigger Property='IsMouseOver' Value='True'><Setter TargetName='box' Property='BorderBrush' Value='#8DBFE4'/></Trigger>
                    <Trigger Property='IsChecked' Value='True'><Setter TargetName='box' Property='BorderBrush' Value='#A8D9FF'/></Trigger>
                  </ControlTemplate.Triggers>
                </ControlTemplate>
              </ToggleButton.Template>
            </ToggleButton>
            <ContentPresenter Margin='10,3,29,3' ClipToBounds='True' VerticalAlignment='Center' IsHitTestVisible='False' Content='{TemplateBinding SelectionBoxItem}' ContentTemplate='{TemplateBinding SelectionBoxItemTemplate}'/>
            <Popup x:Name='PART_Popup' Placement='Bottom' AllowsTransparency='True' IsOpen='{TemplateBinding IsDropDownOpen}' Focusable='False'>
              <Border Margin='0,3' Background='#FB212B38' CornerRadius='8' BorderBrush='#35FFFFFF' BorderThickness='1' Padding='4' MinWidth='{Binding ActualWidth,RelativeSource={RelativeSource TemplatedParent}}' MaxHeight='{TemplateBinding MaxDropDownHeight}'>
                <ScrollViewer VerticalScrollBarVisibility='Auto' CanContentScroll='True'><ItemsPresenter KeyboardNavigation.DirectionalNavigation='Contained'/></ScrollViewer>
              </Border>
            </Popup>
          </Grid>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='ComboBoxItem'>
    <Setter Property='Foreground' Value='#F7FAFF'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='ComboBoxItem'>
          <Border x:Name='item' CornerRadius='6' Padding='9,6' Background='Transparent'>
            <ContentPresenter/>
          </Border>
          <ControlTemplate.Triggers>
            <Trigger Property='IsHighlighted' Value='True'><Setter TargetName='item' Property='Background' Value='#20FFFFFF'/></Trigger>
            <Trigger Property='IsSelected' Value='True'>
              <Setter TargetName='item' Property='Background' Value='#304961'/>
              <Setter Property='Foreground' Value='#EAF6FF'/>
            </Trigger>
          </ControlTemplate.Triggers>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
  <Style TargetType='ScrollBar'>
    <Setter Property='Width' Value='12'/>
    <Setter Property='Template'>
      <Setter.Value>
        <ControlTemplate TargetType='ScrollBar'>
          <Track Name='PART_Track' IsDirectionReversed='True' Orientation='Vertical'>
            <Track.DecreaseRepeatButton><RepeatButton Opacity='0' Command='ScrollBar.PageUpCommand'/></Track.DecreaseRepeatButton>
            <Track.Thumb>
              <Thumb>
                <Thumb.Template>
                  <ControlTemplate TargetType='Thumb'>
                    <Border Background='Transparent'>
                      <Border Margin='4,0,5,0' CornerRadius='2' Background='#60FFFFFF'/>
                    </Border>
                  </ControlTemplate>
                </Thumb.Template>
              </Thumb>
            </Track.Thumb>
            <Track.IncreaseRepeatButton><RepeatButton Opacity='0' Command='ScrollBar.PageDownCommand'/></Track.IncreaseRepeatButton>
          </Track>
        </ControlTemplate>
      </Setter.Value>
    </Setter>
  </Style>
</ResourceDictionary>";
}
